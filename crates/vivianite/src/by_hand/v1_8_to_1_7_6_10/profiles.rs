//! Who is on the server. The client only knows the names of the list, and gets what players look like when they appear.
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_8to1_7_6_10/storage/GameProfileStorage.java

use crate::by_hand::api::remove_unused_color;
use crate::item::Item;
use crate::java;
use crate::nbt::{Compound, List, Tag, TagKind, Text};
use crate::rewriter::colors;
use crate::types::ProfileProperty;
use crate::{Context, Error, ErrorKind};

/// `ArrayListMultimap` holds the profiles by their names. As they are found by who they are too, the ids are enough.
// Instead of: GameProfileStorage #16ccbe2b
#[derive(Debug, Clone, Default)]
pub(crate) struct Profiles {
    all: java::Map<u128, Profile>,
    by_name: java::Map<String, Vec<u128>>,
}

#[derive(Debug, Clone)]
pub(super) struct Profile {
    pub(super) name: String,
    pub(super) display_name: Option<String>,
    pub(super) properties: Vec<ProfileProperty>,
    pub(super) ping: i32,
    pub(super) game_mode: i32,
}

pub(super) const SPECTATOR: i32 = 3;
const PLAYER_HEAD: i32 = 397;

pub(super) fn storage<'a>(context: &'a mut Context<'_>) -> Result<&'a mut Profiles, Error> {
    context.storage::<Profiles>()
}

pub(super) fn get<'a>(context: &'a mut Context<'_>, player: u128) -> Result<Option<&'a mut Profile>, Error> {
    Ok(storage(context)?.all.get_mut(&player))
}

impl Profiles {
    pub(super) fn put(&mut self, player: u128, profile: Profile) -> Result<(), Error> {
        let same = self.by_name.or_put(profile.name.clone(), Vec::new())?;
        if same.len() >= java::MAX_REMEMBERED {
            return Err(ErrorKind::Limit("the players of a name").into());
        }
        // Java never forgets one completely that was put twice
        same.push(player);
        self.all.put(player, profile).map(drop)
    }

    pub(super) fn remove(&mut self, player: u128) -> Option<Profile> {
        let profile = self.all.remove(&player)?;
        if let Some(same) = self.by_name.get_mut(&profile.name) {
            if let Some(place) = same.iter().rposition(|it| *it == player) {
                same.remove(place);
            }
            if same.is_empty() {
                self.by_name.remove(&profile.name);
            }
        }
        Some(profile)
    }

    pub(super) fn named(&self, name: &str) -> &[u128] {
        self.by_name.get(name).map_or(&[], |it| it)
    }

    /// Those whose names begin so, whether in capitals or not
    pub(super) fn beginning_with(&self, prefix: &str) -> Result<Vec<String>, Error> {
        let prefix = java::lower_case(prefix);
        Ok(self.all.entries()?.map(|it| &it.1.name).filter(|it| java::lower_case(it).starts_with(&prefix)).cloned().collect())
    }
}

impl Profile {
    /// `getSkull`: the head of the player, which a spectator is
    pub(super) fn skull(&self, player: u128) -> Result<Item, Error> {
        let text = |it: &str| Tag::String(Text::from(it));
        let mut textures = List::of(TagKind::Compound);
        for property in self.properties.iter().filter(|it| it.name == "textures") {
            let mut texture = Compound::new();
            texture.put("Value", text(&property.value));
            if let Some(signature) = &property.signature {
                texture.put("Signature", text(signature));
            }
            textures.push(Tag::Compound(texture)).map_err(|_| ErrorKind::Malformed("a list of textures"))?;
        }
        let mut properties = Compound::new();
        properties.put("textures", Tag::List(textures));
        let mut owner = Compound::new();
        owner.put("Id", text(&java::uuid(player)));
        owner.put("Properties", Tag::Compound(properties));
        let mut tag = Compound::new();
        tag.put("SkullOwner", Tag::Compound(owner));
        Ok(Item { id: PLAYER_HEAD, amount: 1, data: 3, tag: Some(tag), ..Item::default() })
    }

    /// `getLegacyDisplayName`: a name in the list has 16 characters at most
    pub(super) fn shown_name(&self) -> Result<String, Error> {
        let mut name = self.display_name.clone().unwrap_or_else(|| self.name.clone());
        if java::length(&name) > 16 {
            name = remove_unused_color(Some(&name), b'f')?.unwrap_or_default();
        }
        if java::length(&name) > 16 {
            name = colors::strip(&name);
        }
        if java::length(&name) > 16 {
            name = java::substring(&name, 0, Some(16))?;
        }
        Ok(name)
    }
}
