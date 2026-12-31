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
    /// The few things that steps remember of an entity, one map for each kind of them
    notes: Vec<(usize, Box<dyn Notes>)>,
}

/// `TrackedEntity.data`, by the entity
trait Notes: Any + Send {
    fn remove(&mut self, id: i32);
    fn rename(&mut self, from: i32, to: i32);
    fn clear(&mut self);
}

impl<T: Send + 'static> Notes for HashMap<i32, T> {
    fn remove(&mut self, id: i32) {
        HashMap::remove(self, &id);
    }

    fn rename(&mut self, from: i32, to: i32) {
        if let Some(note) = HashMap::remove(self, &from) {
            self.insert(to, note);
        }
    }

    fn clear(&mut self) {
        HashMap::clear(self);
    }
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

    pub(crate) fn has_sent(&self, step: usize, id: i32) -> bool {
        self.slot(step, id).is_some_and(|it| it & SENT_DATA != 0)
    }

    /// Whether the client has got data of an entity before. From now on it has.
    pub(crate) fn mark_sent(&mut self, step: usize, id: i32) -> bool {
        let Some(place) = self.rows.get_mut(&id).and_then(|it| it.get_mut(step)).filter(|it| **it != 0) else { return false };
        let was_sent = *place & SENT_DATA != 0;
        *place |= SENT_DATA;
        was_sent
    }

    /// `sentEntityData(false)`
    pub(crate) fn forget_sent(&mut self, step: usize, id: i32) {
        if let Some(place) = self.rows.get_mut(&id).and_then(|it| it.get_mut(step)) {
            *place &= !SENT_DATA;
        }
    }

    /// A new entity, which takes the place of one with the same id
    pub(crate) fn add(&mut self, step: usize, id: i32, of_type: EntityType) -> Result<(), Error> {
        self.forget(step, id);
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
        self.forget(step, id);
        let Some(row) = self.rows.get_mut(&id) else { return };
        if let Some(place) = row.get_mut(step) {
            *place = 0;
        }
        if row.iter().all(|it| *it == 0) {
            self.rows.remove(&id);
        }
    }

    /// Gives an entity another id, with all that is known of it. Whether there was one.
    pub(crate) fn rename(&mut self, step: usize, from: i32, to: i32) -> Result<bool, Error> {
        let Some(slot) = self.slot(step, from) else { return Ok(false) };
        if from != to {
            self.forget(step, to);
            self.notes.iter_mut().filter(|it| it.0 == step).for_each(|it| it.1.rename(from, to));
            self.remove(step, from);
            self.put(step, to, slot)?;
        }
        Ok(true)
    }

    /// What a step knows, in the order of the ids
    pub(crate) fn all(&self, step: usize) -> Vec<i32> {
        let mut ids = self.rows.keys().copied().filter(|it| self.slot(step, *it).is_some()).collect::<Vec<_>>();
        ids.sort_unstable();
        ids
    }

    pub(crate) fn clear(&mut self, step: usize) {
        self.notes.iter_mut().filter(|it| it.0 == step).for_each(|it| it.1.clear());
        self.rows.retain(|_, row| {
            if let Some(place) = row.get_mut(step) {
                *place = 0;
            }
            row.iter().any(|it| *it != 0)
        });
    }

    fn forget(&mut self, step: usize, id: i32) {
        self.notes.iter_mut().filter(|it| it.0 == step).for_each(|it| it.1.remove(id));
    }

    fn notes<T: Send + 'static>(&mut self, step: usize) -> Option<&mut HashMap<i32, T>> {
        self.notes.iter_mut().filter(|it| it.0 == step).find_map(|it| (it.1.as_mut() as &mut dyn Any).downcast_mut())
    }

    pub(crate) fn note<T: Send + 'static>(&mut self, step: usize, id: i32) -> Option<&mut T> {
        self.notes(step)?.get_mut(&id)
    }

    /// Remembers something of an entity, if the step knows it
    pub(crate) fn set_note<T: Send + 'static>(&mut self, step: usize, id: i32, note: T) {
        if self.slot(step, id).is_none() {
            return;
        }
        match self.notes(step) {
            Some(notes) => _ = notes.insert(id, note),
            None => self.notes.push((step, Box::new(HashMap::from([(id, note)])))),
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

/// Partly from ViaVersion's `Environment`, by its ids
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Environment {
    Nether,
    #[default]
    Normal,
    End,
}

impl Environment {
    pub(crate) fn of(id: i32) -> Self {
        match id {
            0 => Self::Normal,
            1 => Self::End,
            _ => Self::Nether,
        }
    }

    pub(crate) fn id(self) -> i32 {
        match self {
            Self::Nether => -1,
            Self::Normal => 0,
            Self::End => 1,
        }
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
    /// Until 1.15.2, where a world is one of three
    pub(crate) environment: Environment,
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
            environment: Environment::default(),
            registries: Registries::default(),
        }
    }
}

/// What a single step remembers
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/connection/ProtocolStorablesBase.java
#[derive(Default)]
pub(crate) struct StepState {
    pub(crate) world: World,
    /// What only this step knows of, `Protocol.createStorables`. Few steps have more than one thing.
    storage: Vec<Box<dyn Any + Send>>,
}

impl StepState {
    /// Without making it
    pub(crate) fn known_storage<T: 'static>(&mut self) -> Option<&mut T> {
        self.storage.iter_mut().find_map(|it| it.downcast_mut())
    }

    pub(crate) fn storage<T: Default + Send + 'static>(&mut self) -> Result<&mut T, Error> {
        let known = self.storage.iter().position(|it| it.is::<T>());
        let place = known.unwrap_or_else(|| {
            self.storage.push(Box::new(T::default()));
            self.storage.len() - 1
        });
        let storage = self.storage.get_mut(place).and_then(|it| it.downcast_mut());
        storage.ok_or_else(|| ErrorKind::WrongType { found: "the storage of another step" }.into())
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
        entities.set_note(1, 5, 3_i8);
        entities.set_note(0, 6, 4_i8);
        entities.remove(0, 5);
        assert_eq!((entities.get(0, 5), entities.get(1, 5)), (None, Some(COW)));
        assert_eq!((entities.note(1, 5).copied(), entities.note::<i8>(0, 6)), (Some(3_i8), None));
        entities.add(1, 5, PIG).unwrap();
        assert!(entities.note::<i8>(1, 5).is_none());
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
