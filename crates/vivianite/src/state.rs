//! What a connection remembers for its steps

use crate::data::EntityType;
use crate::item::hash::SyncedNames;
use crate::key::{Key, strip_minecraft_namespace};
use crate::{Error, ErrorKind};
use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;

/// More entities than any client can show. Java has no limit.
pub(crate) const MAX_ENTITIES: usize = 1 << 16;
const SENT_DATA: u16 = 1 << 15;

/// The entities that the client knows, for all steps together.
///
/// Java has a tracker with a map for each step. Nearly all of them know the same entities, so here is one map, and each entity has
/// two bytes per step: its type in that step.
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/data/entity/EntityTrackerBase.java
#[derive(Default)]
pub(crate) struct Entities {
    steps: usize,
    rows: HashMap<i32, Box<[u16]>>,
    /// The few things that a step remembers of an entity
    notes: HashMap<(i32, usize), Note>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Note {
    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v26_3to26_4/storage/HeadYawStorage.java
    HeadYaw(i8),
    // Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/entities/storage/EntityPositionStorage.java
    // Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_14to1_13_2/storage/EntityPositionStorage1_14.java
    Position([f64; 3]),
}

// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/data/entity/TrackedEntityImpl.java
impl Entities {
    pub(crate) fn new(steps: usize) -> Self {
        Self { steps, ..Self::default() }
    }

    fn slot(&self, step: usize, id: i32) -> Option<u16> {
        self.rows.get(&id)?.get(step).copied().filter(|&it| it != 0)
    }

    pub(crate) fn get(&self, step: usize, id: i32) -> Option<EntityType> {
        self.slot(step, id).map(|it| EntityType::from_index((it & !SENT_DATA) - 1))
    }

    /// A new entity, which takes the place of one with the same id
    pub(crate) fn add(&mut self, step: usize, id: i32, of_type: EntityType) -> Result<(), Error> {
        self.notes.remove(&(id, step));
        self.put(step, id, of_type.index() + 1)
    }

    fn put(&mut self, step: usize, id: i32, slot: u16) -> Result<(), Error> {
        if self.rows.len() >= MAX_ENTITIES && !self.rows.contains_key(&id) {
            return Err(ErrorKind::Limit("the number of entities").into());
        }
        let row = self.rows.entry(id).or_insert_with(|| vec![0; self.steps].into());
        if let Some(place) = row.get_mut(step) {
            *place = slot;
        }
        Ok(())
    }

    pub(crate) fn remove(&mut self, step: usize, id: i32) {
        self.notes.remove(&(id, step));
        let Some(row) = self.rows.get_mut(&id) else { return };
        if let Some(place) = row.get_mut(step) {
            *place = 0;
        }
        if row.iter().all(|it| *it == 0) {
            self.rows.remove(&id);
        }
    }

    pub(crate) fn clear(&mut self, step: usize) {
        self.notes.retain(|it, _| it.1 != step);
        self.rows.retain(|_, row| {
            if let Some(place) = row.get_mut(step) {
                *place = 0;
            }
            row.iter().any(|it| *it != 0)
        });
    }

    pub(crate) fn note(&self, step: usize, id: i32) -> Option<Note> {
        self.notes.get(&(id, step)).copied()
    }

    /// Remembers something of an entity, if the step knows it
    pub(crate) fn set_note(&mut self, step: usize, id: i32, note: Note) {
        if self.slot(step, id).is_some() {
            self.notes.insert((id, step), note);
        }
    }
}

// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/data/entity/DimensionDataImpl.java
#[derive(Debug, Clone)]
pub(crate) struct Dimension {
    /// Without the namespace of Minecraft
    pub(crate) name: String,
    pub(crate) id: i32,
    pub(crate) min_y: i32,
    pub(crate) height: i32,
}

/// The names in the registries that the server has sent, by their ids. Nearly all steps have the same ones, which are shared.
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/util/KeyMappings.java
#[derive(Default)]
pub(crate) struct Registries(Vec<(Box<str>, Arc<str>)>);

impl Registries {
    /// Names have no line breaks, so each is a line
    pub(crate) fn lines<'a>(names: impl Iterator<Item = &'a str>) -> Result<String, Error> {
        let mut lines = String::new();
        for name in names {
            Key::parse(name)?;
            lines.push_str(strip_minecraft_namespace(name));
            lines.push('\n');
        }
        Ok(lines)
    }

    pub(crate) fn get(&self, registry: &str) -> Option<&Arc<str>> {
        self.0.iter().find(|it| *it.0 == *registry).map(|it| &it.1)
    }

    pub(crate) fn put(&mut self, registry: &str, lines: Arc<str>) {
        match self.0.iter_mut().find(|it| *it.0 == *registry) {
            Some(known) => known.1 = lines,
            None => self.0.push((registry.into(), lines)),
        }
    }
}

impl SyncedNames for Registries {
    fn name(&self, registry: &str, id: i32) -> Option<Option<&str>> {
        let lines = self.get(registry)?;
        Some(usize::try_from(id).ok().and_then(|it| lines.lines().nth(it)))
    }
}

/// The world that the client is in, as one step knows it
pub(crate) struct World {
    pub(crate) client_entity: Option<i32>,
    /// The number of sections in a chunk, -1 before the first world
    pub(crate) sections: i32,
    pub(crate) min_y: i32,
    pub(crate) name: Option<String>,
    pub(crate) dimension: i32,
    pub(crate) dimensions: Vec<Dimension>,
    /// The number of biomes, -1 before the registry was sent
    pub(crate) biomes: i32,
    pub(crate) insta_build: bool,
    pub(crate) registries: Registries,
}

impl Default for World {
    fn default() -> Self {
        Self {
            client_entity: None,
            sections: -1,
            min_y: 0,
            name: None,
            dimension: -1,
            dimensions: Vec::new(),
            biomes: -1,
            insta_build: false,
            registries: Registries::default(),
        }
    }
}

/// What a single step remembers
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/connection/ProtocolStorablesBase.java
#[derive(Default)]
pub(crate) struct StepState {
    pub(crate) world: World,
    /// What only this step knows of, `Protocol.createStorables`
    storage: Option<Box<dyn Any + Send>>,
}

impl StepState {
    /// Each step has one type for it
    pub(crate) fn storage<T: Default + Send + 'static>(&mut self) -> Result<&mut T, Error> {
        let storage = self.storage.get_or_insert_with(|| Box::new(T::default()));
        storage.downcast_mut().ok_or_else(|| ErrorKind::WrongType { found: "the storage of another step" }.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIG: EntityType = EntityType::from_index(0);
    const COW: EntityType = EntityType::from_index(7);

    #[test]
    fn steps_know_their_own_entities() {
        let mut entities = Entities::new(2);
        entities.add(0, 5, PIG).unwrap();
        entities.add(1, 5, COW).unwrap();
        entities.set_note(1, 5, Note::HeadYaw(3));
        entities.remove(0, 5);
        assert_eq!((entities.get(0, 5), entities.get(1, 5)), (None, Some(COW)));
        assert!(matches!(entities.note(1, 5), Some(Note::HeadYaw(3))) && entities.note(0, 5).is_none());
        entities.add(1, 5, PIG).unwrap();
        assert!(entities.note(1, 5).is_none());
        entities.clear(1);
        assert!(entities.rows.is_empty());
    }

    #[test]
    fn a_server_cannot_add_entities_without_end() {
        let mut entities = Entities::new(1);
        (0..MAX_ENTITIES as i32).for_each(|id| entities.add(0, id, PIG).unwrap());
        assert!(entities.add(0, -1, PIG).is_err());
        entities.add(0, 1, COW).unwrap();
    }
}
