//! Identifiers such as `minecraft:stone`

use crate::{Error, ErrorKind};

const MINECRAFT: &str = "minecraft";
const PREFIX: &str = "minecraft:";

/// `minecraft:stone` and `:stone` are `stone`, all others stay as they are
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/util/Key.java
pub(crate) fn strip_minecraft_namespace(identifier: &str) -> &str {
    identifier.strip_prefix(PREFIX).or_else(|| identifier.strip_prefix(':')).unwrap_or(identifier)
}

/// An identifier that is valid
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/util/MinecraftKey.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/util/CustomKey.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Key<'a> {
    pub(crate) namespace: &'a str,
    pub(crate) path: &'a str,
}

impl<'a> Key<'a> {
    pub(crate) fn parse(identifier: &'a str) -> Result<Self, Error> {
        let (namespace, path) = identifier.split_once(':').unwrap_or((MINECRAFT, identifier));
        let namespace = if namespace.is_empty() { MINECRAFT } else { namespace };
        let in_namespace = |it: u8| matches!(it, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.');
        if namespace.bytes().all(in_namespace) && path.bytes().all(|it| in_namespace(it) || it == b'/') {
            Ok(Self { namespace, path })
        } else {
            Err(ErrorKind::Malformed("an identifier").into())
        }
    }

    /// Whether this is its full text
    pub(crate) fn is(&self, identifier: &str) -> bool {
        identifier.split_once(':') == Some((self.namespace, self.path))
    }
}

/// Names whose places are their ids
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/util/KeyMappings.java
pub(crate) struct KeyMappings(pub(crate) &'static [&'static str]);

impl KeyMappings {
    pub(crate) fn id_to_key(&self, id: i32) -> Option<&'static str> {
        self.0.get(usize::try_from(id).ok()?).copied()
    }

    pub(crate) fn key_to_id(&self, identifier: &str) -> Option<i32> {
        let name = strip_minecraft_namespace(identifier);
        self.0.iter().position(|it| *it == name).and_then(|it| i32::try_from(it).ok())
    }
}
