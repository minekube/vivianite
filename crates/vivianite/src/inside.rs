//! What only the tests against Java look at

use crate::item::hash::Hashing;
pub use crate::item::hash::SyncedNames;
use crate::item::rewrite::Rewriting;
use crate::item::shape::Copying;
use crate::item::{Component, Components, Content, Data};
pub use crate::json::Json;
use crate::rewriter::Rules;
pub use crate::text::{Component as Text, SerializerVersion, convert};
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

    fn copy(&self, id: i32, input: &mut Input<'_>, rewriting: Option<&Rewriting>) -> Result<Vec<u8>, Error> {
        let mut output = Vec::new();
        let mut connection = Connection::new(Arc::clone(&self.route), Box::new(|| 0));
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
