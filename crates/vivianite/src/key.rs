//! Identifiers such as `minecraft:stone`

const PREFIX: &str = "minecraft:";

/// `minecraft:stone` and `:stone` are `stone`, all others stay as they are
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/util/Key.java
pub(crate) fn strip_minecraft_namespace(identifier: &str) -> &str {
    identifier.strip_prefix(PREFIX).or_else(|| identifier.strip_prefix(':')).unwrap_or(identifier)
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
