//! What only the tests against Java look at

use crate::data::StepData;
use crate::item::hash::Hashing;
pub use crate::item::hash::SyncedNames;
use crate::item::rewrite::Rewriting;
use crate::item::shape::Copying;
use crate::item::{Component, Components, Content, Data, components};
use crate::{Error, ErrorKind, Input};

/// The components of one version, next to a step
pub struct ComponentTester {
    components: &'static Components,
    data: &'static StepData,
    is_after: bool,
    is_backwards: bool,
}

impl ComponentTester {
    /// `is_after` takes the version that the client of the step has
    pub fn new(client: &str, server: &str, is_after: bool) -> Option<Self> {
        let version = if is_after { client } else { server };
        let components = match version {
            "26.4" => &components::V26_4,
            "26.3" => &components::V26_3,
            _ => return None,
        };
        let (owner, _, _, data) = crate::data::tables::ALL.iter().find(|it| it.1 == server && it.2 == client)?;
        Some(Self { components, data, is_after, is_backwards: *owner != "ViaVersion" })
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
        self.copy(id, input, Some(&Rewriting { data: self.data, to_client: !self.is_after, is_backwards: self.is_backwards }))
    }

    fn copy(&self, id: i32, input: &mut Input<'_>, rewriting: Option<&Rewriting<'_>>) -> Result<Vec<u8>, Error> {
        let mut output = Vec::new();
        input.nested(|input| match &self.component(id)?.content {
            Content::Value(shape) => shape.copy(input, &mut output, &Copying { components: self.components, rewriting }),
            Content::Items(_) if rewriting.is_some() => Err(ErrorKind::NotPorted("items in components").into()),
            Content::Items(items) => items.write(&mut output, &items.read(input, self.components)?, self.components),
        })?;
        Ok(output)
    }

    /// `None` if Java can't hash it
    pub fn hash(&self, id: i32, bytes: &[u8], synced: &dyn SyncedNames) -> Result<Option<u32>, Error> {
        let component = self.component(id)?;
        let hashing = Hashing { data: self.data, is_mapped: self.is_after, components: self.components, synced };
        let data = match &component.content {
            Content::Value(_) => Data::Bytes(bytes.to_vec()),
            Content::Items(items) => Data::Items(items.read(&mut Input::new(bytes, 512), self.components)?),
        };
        if component.is_hashable { data.digest(component, &hashing).map(Some) } else { Ok(None) }
    }
}
