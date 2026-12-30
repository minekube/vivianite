//! What a connection remembers for dialogs
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/storage/RegistryAndTags.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/storage/ServerLinks.java

use super::text;
use super::view::View;
use crate::generated::v1_21_6_to_1_21_5::RULES;
use crate::java;
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, Tag};
use crate::{Context, Error, ErrorKind, rewriter};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A tag that Java has in several places: it changes a text where it stands, when it shows it, and a click on it is only remembered the
/// first time. So who shows it next has to find it changed.
pub(super) type Shared = Arc<Mutex<Tag>>;

pub(super) fn shared(tag: Tag) -> Shared {
    Arc::new(Mutex::new(tag))
}

pub(super) fn lock(tag: &Shared) -> MutexGuard<'_, Tag> {
    tag.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    Name(&'static str),
    Index(usize),
}

pub(super) fn at<'a>(tag: &'a Tag, path: &[Step]) -> Option<&'a Tag> {
    path.iter().try_fold(tag, |tag, step| match step {
        Step::Name(name) => tag.as_compound()?.get(name),
        Step::Index(index) => tag.as_list()?.tags().get(*index),
    })
}

fn at_mut<'a>(tag: &'a mut Tag, path: &[Step]) -> Option<&'a mut Tag> {
    path.iter().try_fold(tag, |tag, step| match step {
        Step::Name(name) => tag.as_compound_mut()?.get_mut(name),
        Step::Index(index) => tag.as_list_mut()?.iter_mut().nth(*index),
    })
}

/// A text by its place in what the server has sent
#[derive(Debug, Clone)]
pub(super) struct TextAt {
    source: Shared,
    path: Box<[Step]>,
}

impl TextAt {
    pub(super) fn new(source: &Shared, path: &[Step], name: &'static str) -> Self {
        Self { source: Arc::clone(source), path: [path, &[Step::Name(name)]].concat().into() }
    }

    /// All of the tag
    pub(super) fn whole(source: &Shared) -> Self {
        Self { source: Arc::clone(source), path: Box::default() }
    }

    /// As it is right now
    pub(super) fn get(&self) -> Result<Tag, Error> {
        at(&lock(&self.source), &self.path).cloned().ok_or_else(|| java::NULL.into())
    }

    pub(super) fn change<T>(&self, change: impl FnOnce(&mut Tag) -> Result<T, Error>) -> Result<T, Error> {
        change(at_mut(&mut lock(&self.source), &self.path).ok_or(java::NULL)?)
    }

    /// `handleTag`: changes it where it is
    pub(super) fn show(&self, context: &mut Context<'_>) -> Result<Tag, Error> {
        self.change(|tag| {
            rewriter::text::process(RULES, context, Some(tag))?;
            Ok(tag.clone())
        })
    }
}

/// So many ids all tags of dialogs can have together. Java has no limit.
const MAX_IDS: usize = 1 << 18;
/// Links are compared with each other
const MAX_LINKS: i32 = 1 << 12;

#[derive(Default)]
pub(super) struct Dialogs {
    /// By their ids. All of them have valid names, but not all have a dialog.
    names: Vec<String>,
    registry: HashMap<String, Shared>,
    tags: HashMap<String, Vec<i32>>,
    ids: usize,
    /// The labels, as Java doesn't manage to give anybody the address behind one. `None` if no server has sent links.
    pub(super) links: Option<Vec<Option<Shared>>>,
    pub(super) events: ClickEvents,
    /// The one that the client sees
    pub(super) open: Option<Box<View>>,
    /// `FAKE_ID_COUNTER`, minus the first one. In Java all connections have one together.
    pub(super) used_containers: i32,
}

pub(super) fn of<'a>(context: &'a mut Context<'_>) -> Result<&'a mut Dialogs, Error> {
    context.storage()
}

impl Dialogs {
    pub(super) fn set_registry(&mut self, names: Vec<String>, registry: HashMap<String, Shared>) {
        (self.names, self.registry) = (names, registry);
    }

    pub(super) fn by_id(&self, id: i32) -> Result<Shared, Error> {
        let name = usize::try_from(id).ok().and_then(|it| self.names.get(it)).ok_or(java::NULL)?;
        self.by_name(name)
    }

    pub(super) fn by_name(&self, name: &str) -> Result<Shared, Error> {
        self.registry.get(strip_minecraft_namespace(name)).cloned().ok_or_else(|| java::NULL.into())
    }

    pub(super) fn by_tag(&self, name: &str) -> Result<Vec<Shared>, Error> {
        let ids = self.tags.get(strip_minecraft_namespace(name)).ok_or(java::NULL)?;
        ids.iter().map(|it| self.by_id(*it)).collect()
    }

    fn put_tag(&mut self, name: &str, ids: &[i32]) -> Result<(), Error> {
        // An empty one takes room too
        let size = |ids: &[i32]| ids.len() + name.len() + 16;
        let old = self.tags.insert(strip_minecraft_namespace(name).into(), ids.into());
        self.ids = (self.ids + size(ids)).saturating_sub(old.map_or(0, |it| size(&it)));
        if self.ids > MAX_IDS { Err(ErrorKind::Limit("the tags of dialogs").into()) } else { Ok(()) }
    }
}

// Instead of: RegistryAndTags.storeTags/2 #4865aaba
pub(crate) fn store_tags(context: &mut Context<'_>, key: &str, ids: &[i32]) -> Result<(), Error> {
    of(context)?.put_tag(key, ids)
}

/// `storeServerLinks`
#[derive(Default)]
pub(super) struct NewLinks(Vec<Option<Tag>>);

impl NewLinks {
    pub(super) fn check(length: i32) -> Result<(), Error> {
        if length > MAX_LINKS { Err(ErrorKind::Limit("the links of a server").into()) } else { Ok(()) }
    }

    /// Two with the same label are one
    pub(super) fn add(&mut self, label: Option<Tag>) {
        if !self.0.contains(&label) {
            self.0.push(label);
        }
    }

    pub(super) fn add_known(&mut self, id: i32) {
        let name = match id {
            1 => "community_guidelines",
            2 => "support",
            3 => "status",
            4 => "feedback",
            5 => "community",
            6 => "website",
            7 => "forums",
            8 => "news",
            9 => "announcements",
            _ => "report_bug",
        };
        self.add(Some(text::translate(&*format!("known_server_link.{name}"))));
    }

    pub(super) fn finish(self) -> Vec<Option<Shared>> {
        self.0.into_iter().map(|it| it.map(shared)).collect()
    }
}

/// What the client can only do with a command that this step makes up for it.
///
/// Every text with one is remembered, and nobody says when it isn't seen any more. Java remembers all of them forever. Here the oldest
/// ones are forgotten when there are too many, and then their command goes to the server.
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/storage/ClickEvents.java
#[derive(Default)]
pub(super) struct ClickEvents {
    known: HashMap<u128, (Shared, usize)>,
    order: VecDeque<u128>,
    size: usize,
}

const MAX_EVENTS: usize = 4096;
const MAX_EVENT_BYTES: usize = 8 << 20;

impl ClickEvents {
    fn put(&mut self, mut id: u128, event: &Compound) -> u128 {
        while self.known.contains_key(&id) {
            id = id.wrapping_add(1);
        }
        let event = Tag::Compound(event.clone());
        let size = size_of(&event);
        self.known.insert(id, (shared(event), size));
        self.order.push_back(id);
        self.size += size;
        while self.order.len() > MAX_EVENTS || self.size > MAX_EVENT_BYTES {
            let Some((_, size)) = self.order.pop_front().and_then(|it| self.known.remove(&it)) else { break };
            self.size -= size;
        }
        id
    }

    pub(super) fn get(&self, command: &str) -> Option<Shared> {
        let id = command.strip_prefix(PREFIX)?;
        let number = u128::from_str_radix(&id.replace('-', ""), 16).ok()?;
        self.known.get(&number).filter(|_| java::uuid(number) == id).map(|it| Arc::clone(&it.0))
    }
}

const PREFIX: &str = "vv_";

/// About how much memory a tag takes. It isn't nested deeper than it was read.
pub(super) fn size_of(tag: &Tag) -> usize {
    32 + match tag {
        Tag::ByteArray(it) => it.len(),
        Tag::String(it) => it.as_bytes().len(),
        Tag::List(it) => it.tags().iter().map(size_of).sum(),
        Tag::Compound(it) => it.iter().map(|(name, tag)| 16 + name.as_bytes().len() + size_of(tag)).sum(),
        Tag::IntArray(it) => 4 * it.len(),
        Tag::LongArray(it) => 8 * it.len(),
        _ => 0,
    }
}

/// Java asks for another random number if one is taken. The next one does it as well, and doesn't need a caller whose numbers change.
// Instead of: ClickEvents.storeClickEvent/1 #a2a04a68
pub(crate) fn store_click_event(context: &mut Context<'_>, event: &Compound) -> Result<String, Error> {
    let id = java::random_uuid(context);
    let id = of(context)?.events.put(id, event);
    Ok(format!("{PREFIX}{}", java::uuid(id)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_events_are_forgotten() {
        let mut events = ClickEvents::default();
        let event = |size: usize| [("a", Tag::ByteArray(vec![0; size].into()))].into_iter().collect::<Compound>();
        let command = |id| format!("{PREFIX}{}", java::uuid(id));
        assert_eq!([events.put(7, &event(1)), events.put(7, &event(2))], [7, 8]);
        assert!(events.get(&command(8)).is_some());
        assert!(events.get(&command(8).replace('-', "")).is_none() && events.get("vv_").is_none());
        (0..MAX_EVENTS).for_each(|_| _ = events.put(7, &event(0)));
        assert!(events.get(&command(8)).is_none() && events.get(&command(9)).is_some());
        events.put(1 << 80, &event(MAX_EVENT_BYTES / 2));
        events.put(1 << 80, &event(MAX_EVENT_BYTES / 2));
        assert_eq!((events.known.len(), events.order.len()), (1, 1));
        assert!(events.size <= MAX_EVENT_BYTES);
    }
}
