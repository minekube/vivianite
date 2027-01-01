//! What only the tests against Java look at

use crate::by_hand::v1_20_3_to_1_20_5::texts;
use crate::item::hash::Hashing;
pub use crate::item::hash::SyncedNames;
use crate::item::rewrite::Rewriting;
use crate::item::shape::Copying;
use crate::item::{Component, Components, Content, Data, Entries, Entry, Item};
pub use crate::json::Json;
use crate::nbt::Tag;
use crate::rewriter::Rules;
pub use crate::text::{Component as Text, SerializerVersion, convert};
use crate::types::VarInt;
use crate::{Connection, Context, Direction, Error, ErrorKind, Input, ProtocolVersion, Route};
use std::cell::RefCell;
use std::sync::Arc;

/// The components of one version, next to a step
pub struct ComponentTester {
    components: &'static Components,
    rules: Rules,
    is_after: bool,
    /// Texts in components are changed with a connection
    route: Arc<Route>,
}

impl ComponentTester {
    /// `is_after` takes the version that the client of the step has
    pub fn new(client: ProtocolVersion, server: ProtocolVersion, is_after: bool) -> Option<Self> {
        let route = Route::new(client, server).ok()?;
        let rules = route.at(Direction::Serverbound, route.base())?.1.registry.rules?;
        let (before, after) = rules.version_types()?;
        Some(Self { components: if is_after { after } else { before }.components, rules, is_after, route: Arc::new(route) })
    }

    pub fn names(&self) -> impl Iterator<Item = Option<&'static str>> {
        self.components.iter().map(|it| it.map(|it| it.name))
    }

    fn component(&self, id: i32) -> Result<&'static Component, Error> {
        self.components.get(id)
    }

    /// Reads and writes a value
    pub fn again(&self, id: i32, input: &mut Input<'_>) -> Result<Vec<u8>, Error> {
        self.copy(id, input, None)
    }

    /// What the step makes of a value
    pub fn change(&self, id: i32, input: &mut Input<'_>) -> Result<Vec<u8>, Error> {
        self.copy(id, input, Some(&Rewriting { rules: self.rules, to_client: !self.is_after }))
    }

    /// How the items in texts have a component, in a compound. `None` stands for a component that the item doesn't have.
    pub fn to_tag(&self, id: i32, input: Option<&[u8]>) -> Result<Tag, Error> {
        let kind = self.component(id)?;
        let entry = match input {
            Some(bytes) => {
                let mut input = Vec::new();
                VarInt::put(&mut input, id);
                input.extend_from_slice(bytes);
                Item::read_entry(&mut Input::new(&input, 512), self.components, false)?
            }
            None => Entry { kind, id, data: Data::Removed },
        };
        let mut entries = Entries::default();
        entries.put(entry);
        let mut connection = Connection::new(Arc::clone(&self.route), Box::new(|| 0), || 0);
        let mut context = Context { connection: &mut connection, step: self.route.base() };
        texts::to_tag(&mut context, &mut entries).map(Tag::Compound)
    }

    /// The way back, without the id
    pub fn from_tag(&self, tag: &Tag) -> Result<Vec<u8>, Error> {
        let Tag::Compound(tag) = tag else { return Err(ErrorKind::Malformed("a compound").into()) };
        let mut connection = Connection::new(Arc::clone(&self.route), Box::new(|| 0), || 0);
        let mut context = Context { connection: &mut connection, step: self.route.base() };
        let entries = texts::to_data(&mut context, tag)?;
        let mut output = Vec::new();
        for entry in entries.iter().filter(|it| !matches!(it.data, Data::Removed)) {
            entry.write(&mut output, self.components)?;
        }
        Ok(output)
    }

    fn copy(&self, id: i32, input: &mut Input<'_>, rewriting: Option<&Rewriting>) -> Result<Vec<u8>, Error> {
        let mut output = Vec::new();
        let mut connection = Connection::new(Arc::clone(&self.route), Box::new(|| 0), || 0);
        let mut context = Context { connection: &mut connection, step: self.route.base() };
        let context = RefCell::new(&mut context);
        let copying = Copying { components: self.components, rewriting, texts: None, context: Some(&context) };
        input.nested(|input| match &self.component(id)?.content {
            Content::Value(shape) => shape.copy(input, &mut output, &copying),
            Content::Items(_) if rewriting.is_some() => Err(ErrorKind::NotPorted("items in components").into()),
            Content::Items(items) => items.write(&mut output, &items.read(input, self.components)?, self.components),
        })?;
        Ok(output)
    }

    /// Whether the component has items inside
    pub fn has_items(&self, id: i32) -> Result<bool, Error> {
        Ok(matches!(self.component(id)?.content, Content::Items(_)))
    }

    /// `None` if Java can't hash it
    pub fn hash(&self, id: i32, bytes: &[u8], synced: &dyn SyncedNames) -> Result<Option<u32>, Error> {
        let component = self.component(id)?;
        let hashing = Hashing { data: self.rules.data(), is_mapped: self.is_after, components: self.components, synced };
        let data = match &component.content {
            Content::Value(_) => Data::Bytes(bytes.to_vec()),
            Content::Items(items) => Data::Items(items.read(&mut Input::new(bytes, 512), self.components)?),
        };
        if component.is_hashable { data.digest(component, &hashing).map(Some) } else { Ok(None) }
    }
}

pub use crate::by_hand::v1_12_2_to_1_13::connections::{BlockConnectionStorage, NeighbourUpdate, connects, is_welcome};

/// What 1.12.2 to 1.13 does with the blocks of a chunk after they have the ids of 1.13. The packet of 1.13 before and after it, and those that follow.
pub fn connect_chunk(
    storage: &mut BlockConnectionStorage,
    server: ProtocolVersion,
    packet: &[u8],
) -> Result<(Vec<u8>, Vec<NeighbourUpdate>), Error> {
    let kind: &crate::chunk::old::OldChunkType = crate::chunk::old::chunk_1_13(crate::state::Environment::Normal);
    let mut chunk = crate::types::Type::read(kind, &mut Input::new(packet, Input::CLIENTBOUND_DEPTH))?;
    for (y, section) in (0..).zip(&chunk.sections) {
        let Some(section) = section else { continue };
        if chunk.biomes.is_none() {
            storage.unload_section(chunk.x, y, chunk.z);
        }
        storage.store_section(chunk.x, y, chunk.z, &section.blocks)?;
    }
    storage.connect_blocks(server, &mut chunk)?;
    let mut updates = Vec::new();
    for (y, _) in (0..).zip(&chunk.sections).filter(|it| it.1.is_some()) {
        updates.extend(storage.update_neighbours(server, chunk.x, chunk.z, y)?);
    }
    let mut output = Vec::new();
    crate::types::Type::write(kind, &mut output, &chunk)?;
    Ok((output, updates))
}
