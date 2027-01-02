//! Who is on the server. The client only knows the names of the list, and gets what players look like when they appear.
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_8to1_7_6_10/storage/GameProfileStorage.java

use crate::by_hand::api::remove_unused_color;
use crate::item::Item;
use crate::java;
use crate::nbt::{Compound, List, Tag, TagKind, Text};
use crate::rewriter::colors;
use crate::types::ProfileProperty;
use crate::{Context, Error, ErrorKind};
use std::collections::BTreeSet;
use std::ops::Range;

/// `ArrayListMultimap` holds the profiles by their names. As they are found by who they are too, the ids are enough.
// Instead of: GameProfileStorage #7824d7dc
#[derive(Debug, Clone, Default)]
pub(crate) struct Profiles {
    all: java::Map<u128, Profile>,
    by_name: java::Map<String, Vec<u128>>,
    shown: Shown,
}

/// So many players can have the same text in the list
const MAX_ALIKE: u16 = 4096;

/// What stands in the list of the client, which knows a line by its text
#[derive(Debug, Clone, Default)]
struct Shown {
    all: java::Set<String>,
    numbered: java::Map<String, Numbers>,
}

/// Those that only differ in their number, which has as many digits in each of them. Java tries all numbers from 0 on for every player, which
/// takes seconds if there are thousands.
#[derive(Debug, Clone, Default)]
struct Numbers {
    /// All before this one are taken
    next: u16,
    /// But these, whose players are gone
    free: BTreeSet<u16>,
}

/// How many digits a number has, and the numbers that have so many
const DIGITS: [(usize, Range<u16>); 3] = [(1, 0..0x10), (2, 0x10..0x100), (3, 0x100..MAX_ALIKE)];

/// Codes of colors that nobody sees
fn suffix(number: u16) -> String {
    format!("{number:x}").chars().flat_map(|it| [colors::COLOR, it]).collect()
}

/// The ways to read a text as one with a number: what is in front of it, and what it is
fn readings(shown: &str) -> impl Iterator<Item = (String, u16)> {
    let (mut rest, mut number, mut digits) = (shown, 0, DIGITS.iter());
    std::iter::from_fn(move || {
        let digit = rest.chars().next_back()?;
        // As it is written here
        let value = digit.to_digit(16).filter(|_| !digit.is_ascii_uppercase())?;
        rest = rest.strip_suffix(digit)?.strip_suffix(colors::COLOR)?;
        let (count, range) = digits.next()?;
        number += (value as u16) << (4 * (count - 1));
        Some(range.contains(&number).then(|| (key(rest, *count), number)))
    })
    .flatten()
}

/// Of the texts that begin so and have so many digits
fn key(begin: &str, digits: usize) -> String {
    format!("{digits}{begin}")
}

impl Shown {
    fn add(&mut self, shown: String) -> Result<bool, Error> {
        for (key, number) in readings(&shown) {
            if let Some(numbers) = self.numbered.get_mut(&key) {
                numbers.free.remove(&number);
            }
        }
        self.all.add(shown)
    }

    fn remove(&mut self, shown: &str) {
        if !self.all.remove(shown) {
            return;
        }
        for (key, number) in readings(shown) {
            let Some(numbers) = self.numbered.get_mut(&key) else { continue };
            if number < numbers.next {
                numbers.free.insert(number);
            }
            // Nobody has one of them anymore
            let first = DIGITS.iter().map(|it| it.1.start).rfind(|it| *it <= number).unwrap_or(0);
            if numbers.free.len() >= usize::from(numbers.next.saturating_sub(first)) {
                self.numbered.remove(&key);
            }
        }
    }

    /// `assignLegacyDisplayName`: the name, or else the one with the lowest number that is free
    fn unique(&mut self, name: String) -> Result<String, Error> {
        if self.add(name.clone())? {
            return Ok(name);
        }
        for (digits, range) in DIGITS {
            let mut begin = java::substring(&name, 0, Some(java::length(&name).min(16 - 2 * digits as i32)))?;
            if begin.ends_with(colors::COLOR) {
                begin.pop();
            }
            let numbers = self.numbered.or_put(key(&begin, digits), Numbers { next: range.start, free: BTreeSet::new() })?;
            let number = numbers.free.pop_first().or_else(|| {
                let taken = |it: &u16| self.all.contains(format!("{begin}{}", suffix(*it)).as_str());
                let number = (numbers.next..range.end).find(|it| !taken(it));
                numbers.next = number.map_or(range.end, |it| it + 1);
                number
            });
            if let Some(number) = number {
                let unique = format!("{begin}{}", suffix(number));
                self.add(unique.clone())?;
                return Ok(unique);
            }
        }
        Err(ErrorKind::Limit("the players that look the same in the list").into())
    }
}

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
        profile.shown = self.shown.unique(profile.shortened()?)?;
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
        let shown = self.shown.unique(shortened)?;
        self.all.get_mut(&player).ok_or(java::NULL)?.shown.clone_from(&shown);
        Ok(shown)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// As Java looks for a name
    fn slow(known: &mut HashSet<String>, name: &str) -> String {
        if known.insert(name.to_owned()) {
            return name.to_owned();
        }
        for number in 0.. {
            let suffix = suffix(number);
            let mut unique = java::substring(name, 0, Some(java::length(name).min(16 - java::length(&suffix)))).unwrap();
            if unique.ends_with(colors::COLOR) {
                unique.pop();
            }
            unique.push_str(&suffix);
            if known.insert(unique.clone()) {
                return unique;
            }
        }
        unreachable!()
    }

    #[test]
    fn names_are_those_of_java() {
        // Some of them look as if they had a number, and some are the same when they are cut
        let names = [
            "a",
            "a§0",
            "a§1",
            "a§1§2",
            "a§f",
            "§",
            "§1",
            "",
            "0123456789abcdef",
            "0123456789abcd§1",
            "0123456789ab§2§0",
            "0123456789abc§e",
        ];
        let (mut shown, mut known, mut all) = (Shown::default(), HashSet::new(), Vec::new());
        let mut random = 1_u32;
        let mut next = |below: usize| {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (random >> 8) as usize % below
        };
        for step in 0..40_000 {
            // First they become more, then less, and so on
            if all.is_empty() || next(10) < if step / 5000 % 2 == 0 { 7 } else { 3 } {
                let name = names[next(names.len())];
                let unique = shown.unique(name.to_owned()).unwrap();
                assert_eq!(unique, slow(&mut known, name));
                all.push(unique);
            } else {
                let gone = all.swap_remove(next(all.len()));
                shown.remove(&gone);
                known.remove(&gone);
            }
        }
        for gone in all {
            shown.remove(&gone);
        }
        assert!(shown.all.is_empty() && shown.numbered.is_empty());
    }
}
