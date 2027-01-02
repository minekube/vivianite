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
// Instead of: GameProfileStorage #7824d7dc
#[derive(Debug, Clone, Default)]
pub(crate) struct Profiles {
    all: java::Map<u128, Profile>,
    by_name: java::Map<String, Vec<u128>>,
    /// What stands in the list of the client, which knows a line by its text
    shown: java::Set<String>,
}

/// So many players can have the same text in the list
const MAX_ALIKE: u32 = 4096;

#[derive(Debug, Clone)]
pub(super) struct Profile {
    pub(super) name: String,
    pub(super) display_name: Option<String>,
    /// `legacyDisplayName`, which [Profiles] finds
    pub(super) shown: String,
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
    /// Gives what the client has for it in the list
    pub(super) fn put(&mut self, player: u128, mut profile: Profile) -> Result<String, Error> {
        profile.shown = self.unique(profile.shortened()?)?;
        let shown = profile.shown.clone();
        let same = self.by_name.or_put(profile.name.clone(), Vec::new())?;
        if same.len() >= java::MAX_REMEMBERED {
            return Err(ErrorKind::Limit("the players of a name").into());
        }
        same.push(player);
        self.all.put(player, profile)?;
        Ok(shown)
    }

    /// `updateDisplayName`
    pub(super) fn show_as(&mut self, player: u128, name: Option<String>) -> Result<String, Error> {
        let profile = self.all.get_mut(&player).ok_or(java::NULL)?;
        self.shown.remove(&profile.shown);
        profile.display_name = name;
        let shortened = profile.shortened()?;
        let shown = self.unique(shortened)?;
        self.all.get_mut(&player).ok_or(java::NULL)?.shown.clone_from(&shown);
        Ok(shown)
    }

    /// `assignLegacyDisplayName`: codes of colors that nobody sees keep those apart that are the same
    fn unique(&mut self, name: String) -> Result<String, Error> {
        if self.shown.add(name.clone())? {
            return Ok(name);
        }
        for number in 0..MAX_ALIKE {
            let suffix: String = format!("{number:x}").chars().flat_map(|it| [colors::COLOR, it]).collect();
            let mut unique = java::substring(&name, 0, Some(java::length(&name).min(16 - java::length(&suffix))))?;
            if unique.ends_with(colors::COLOR) {
                unique.pop();
            }
            unique.push_str(&suffix);
            if self.shown.add(unique.clone())? {
                return Ok(unique);
            }
        }
        Err(ErrorKind::Limit("the players that look the same in the list").into())
    }

    pub(super) fn remove(&mut self, player: u128) -> Option<Profile> {
        let profile = self.all.remove(&player)?;
        self.shown.remove(&profile.shown);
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

    /// The first who has this name, whether in capitals or not
    pub(super) fn first_named(&self, name: &str) -> Result<Option<u128>, Error> {
        Ok(self.all.entries()?.into_iter().find(|it| java::equals_ignore_case(name, Some(&it.1.name))).map(|it| *it.0))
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

    /// `shortenDisplayName`: a name in the list has 16 characters at most
    fn shortened(&self) -> Result<String, Error> {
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
