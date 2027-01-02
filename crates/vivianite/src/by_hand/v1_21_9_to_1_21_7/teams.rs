//! The teams of the server that mannequins are in. Each of them has a team of its own for older clients, where its name is.

use super::MannequinData;
use crate::generated::v1_21_9_to_1_21_7::protocol_storables1_21_9::ProtocolStorables1_21_9;
use crate::java::{self, NULL};
use crate::nbt::{Compound, List, Tag};
use crate::packets::clientbound_play_1_21_6::SET_PLAYER_TEAM;
use crate::types::{BYTE, STRING, STRING_ARRAY, TRUSTED_TAG, VAR_INT};
use crate::{Context, EXTRA_PACKET, Error, Wrapper};

const UUID_LENGTH: usize = 36;

/// What the server has said about a team
#[derive(Debug, Clone)]
struct Settings {
    flags: i8,
    nametag: i32,
    collision: i32,
    color: i32,
    prefix: Tag,
    suffix: Tag,
}

impl Default for Settings {
    fn default() -> Self {
        let nothing = || Tag::String("".into());
        Self { flags: 0, nametag: 0, collision: 0, color: 15, prefix: nothing(), suffix: nothing() }
    }
}

/// Another mannequin can have got the same id, but never the same name
#[derive(Debug, Clone)]
struct Mannequin {
    entity: i32,
    name: String,
}

// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_9to1_21_7/storage/MannequinTeamStorage.java
// Instead of: MannequinTeamStorage #d80248e1
#[derive(Debug, Clone, Default)]
pub(crate) struct MannequinTeamStorage {
    teams: java::Map<String, Settings>,
    team_by_entry: java::Map<String, String>,
    mannequins: java::Map<String, Mannequin>,
}

impl MannequinTeamStorage {
    pub(super) fn remove_mannequin(&mut self, uuid: u128, name: &str) {
        let uuid = java::uuid(uuid);
        if self.mannequins.get(&uuid).is_some_and(|it| it.name == name) {
            self.mannequins.remove(&uuid);
        }
    }

    fn settings(&self, uuid: u128) -> Settings {
        let team = self.team_by_entry.get(&java::uuid(uuid));
        team.and_then(|it| self.teams.get(it)).cloned().unwrap_or_default()
    }

    fn in_team(&self, team: &str) -> Result<Vec<Mannequin>, Error> {
        let in_team = |entry: &String| self.team_by_entry.get(entry).is_some_and(|it| it == team);
        Ok(self.mannequins.entries()?.filter(|it| in_team(it.0)).map(|it| it.1.clone()).collect())
    }

    fn add_entries(&mut self, team: &str, entries: &[String]) -> Result<Vec<Mannequin>, Error> {
        let mut changed = Vec::new();
        for entry in entries.iter().filter(|it| java::length(it) == UUID_LENGTH as i32) {
            self.team_by_entry.put(entry.clone(), team.to_owned())?;
            changed.extend(self.mannequins.get(entry).cloned());
        }
        Ok(changed)
    }

    fn remove_entries(&mut self, team: &str, entries: &[String]) -> Vec<Mannequin> {
        let mut changed = Vec::new();
        for entry in entries {
            if self.team_by_entry.get(entry).is_some_and(|it| it == team) {
                self.team_by_entry.remove(entry);
                changed.extend(self.mannequins.get(entry).cloned());
            }
        }
        changed
    }
}

pub(super) fn storage<'a>(context: &'a mut Context<'_>) -> Result<&'a mut MannequinTeamStorage, Error> {
    Ok(&mut context.storage::<ProtocolStorables1_21_9>()?.mannequin_team_storage)
}

// Instead of: MannequinTeamStorage.addMannequin/1 #83634d52
pub(crate) fn add_mannequin(context: &mut Context<'_>, entity: i32) -> Result<(), Error> {
    let mannequin = context.note::<MannequinData>(entity).ok_or(NULL)?;
    let (uuid, name) = (java::uuid(mannequin.uuid), mannequin.name.clone());
    storage(context)?.mannequins.put(uuid, Mannequin { entity, name }).map(drop)
}

// Instead of: EntityTracker1_21_9.clear/0 #f934f92a
pub(crate) fn after_reset(context: &mut Context<'_>) -> Result<(), Error> {
    *storage(context)? = MannequinTeamStorage::default();
    Ok(())
}

// Instead of: EntityPacketRewriter1_21_9.registerPackets/0 SET_PLAYER_TEAM #f751e820
pub(crate) fn set_player_team(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let team = wrapper.get(STRING, 0)?.clone();
    let action = *wrapper.get(BYTE, 0)?;
    if matches!(action, 0 | 2) {
        let settings = Settings {
            flags: *wrapper.get(BYTE, 1)?,
            nametag: *wrapper.get(VAR_INT, 0)?,
            collision: *wrapper.get(VAR_INT, 1)?,
            color: *wrapper.get(VAR_INT, 2)?,
            prefix: wrapper.get(TRUSTED_TAG, 1)?.clone().ok_or(NULL)?,
            suffix: wrapper.get(TRUSTED_TAG, 2)?.clone().ok_or(NULL)?,
        };
        storage(context)?.teams.put(team.clone(), settings)?;
    }
    let entries: &[String] = if matches!(action, 0 | 3 | 4) { wrapper.passthrough(STRING_ARRAY)? } else { &[] };
    let storage = storage(context)?;
    let changed = match action {
        0 => {
            storage.add_entries(&team, entries)?;
            storage.in_team(&team)?
        }
        1 => {
            let members = storage.in_team(&team)?;
            storage.teams.remove(&team);
            storage.team_by_entry.retain(|it| *it != team);
            members
        }
        2 => storage.in_team(&team)?,
        3 => storage.add_entries(&team, entries)?,
        4 => storage.remove_entries(&team, entries),
        _ => Vec::new(),
    };
    for Mannequin { entity, name } in changed {
        if context.note::<MannequinData>(entity).is_some_and(|it| it.name == name) {
            send_team(context, entity)?;
        }
    }
    Ok(())
}

// Instead of: EntityPacketRewriter1_21_9.sendMannequinTeam/2 #af291b86
pub(crate) fn send_team(context: &mut Context<'_>, entity: i32) -> Result<(), Error> {
    let mannequin = context.note::<MannequinData>(entity).ok_or(NULL)?;
    let (uuid, name, is_visible) = (mannequin.uuid, mannequin.name.clone(), mannequin.custom_name_visible);
    let is_known = std::mem::replace(&mut mannequin.has_team, true);
    // Clients before 1.19.3 always show it in the list of players
    let shown = mannequin.display_name.clone().unwrap_or_else(|| Tag::String(if is_visible { "Mannequin" } else { "" }.into()));
    let Settings { flags, nametag, collision, color, prefix, suffix } = storage(context)?.settings(uuid);

    context.spend(EXTRA_PACKET + prefix.size() + suffix.size() + 2 * shown.size())?;

    let mut team = Wrapper::new(SET_PLAYER_TEAM);
    team.write(STRING, name.clone());
    team.write(BYTE, if is_known { 2 } else { 0 });
    team.write(TRUSTED_TAG, Some(shown.clone()));
    team.write(BYTE, flags);
    team.write(VAR_INT, if is_visible { nametag } else { 1 }); // Never
    team.write(VAR_INT, collision);
    team.write(VAR_INT, color);
    // The name doesn't look like the prefix, as both are in a text without a look
    let mut joined = Compound::new();
    joined.put("text", Tag::String("".into()));
    joined.put("extra", Tag::List(List::from_tags(vec![prefix, shown])));
    team.write(TRUSTED_TAG, Some(Tag::Compound(joined)));
    team.write(TRUSTED_TAG, Some(suffix));
    if !is_known {
        team.write(STRING_ARRAY, vec![name]);
    }
    context.send(team)
}
