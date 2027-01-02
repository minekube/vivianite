//! Particles have names, maps come in columns, and the border of the world is only seen as sparks

use super::items::to_client;
use crate::chunk::old::{CHUNKS_1_8, PACKED_CHUNKS};
use crate::generated::v1_8_to_1_7_6_10::RULES;
use crate::generated::v1_8_to_1_7_6_10::player_session_storage::PlayerSessionStorage;
use crate::generated::v1_8_to_1_7_6_10::scoreboard_tracker::{self, ScoreboardTracker};
use crate::generated::v1_8_to_1_7_6_10::world_border_emulator::{self, WorldBorderEmulator};
use crate::item::Item;
use crate::java;
use crate::packets::clientbound_play_1_7_2_5::SET_DISPLAY_OBJECTIVE;
use crate::packets::clientbound_play_1_7_2_5::{LEVEL_PARTICLES, MAP_ITEM_DATA};
use crate::protocol::Turn;
use crate::rewriter::legacy_items;
use crate::types::{BOOLEAN, BYTE, BYTE_ARRAY_PRIMITIVE, FLOAT, INT, REMAINING_BYTES, SHORT, STRING, UNSIGNED_BYTE, VAR_INT};
use crate::{Context, Direction, Error, Options, Output, State, Wrapper};

// Needs: WorldBorderEmulator.getSize/0
// Needs: ScoreboardTracker.getPlayerTeamColor/1
// Needs: ScoreboardTracker.getTeam/1
// Needs: ScoreboardTracker.removeObjective/1

// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_8to1_7_6_10/data/Particles1_8.java
const PARTICLES: [&str; 42] = [
    "explode",
    "largeexplode",
    "hugeexplosion",
    "fireworksSpark",
    "bubble",
    "splash",
    "wake",
    "suspended",
    "depthsuspend",
    "crit",
    "magicCrit",
    "smoke",
    "largesmoke",
    "spell",
    "instantSpell",
    "mobSpell",
    "mobSpellAmbient",
    "witchMagic",
    "dripWater",
    "dripLava",
    "angryVillager",
    "happyVillager",
    "townaura",
    "note",
    "portal",
    "enchantmenttable",
    "flame",
    "lava",
    "footstep",
    "cloud",
    "reddust",
    "snowballpoof",
    "snowshovel",
    "slime",
    "heart",
    "barrier",
    "iconcrack",
    "blockcrack",
    "blockdust",
    "droplet",
    "take",
    "mobappearance",
];
const ITEM: &str = "iconcrack";
const BLOCK: &str = "blockcrack";
const DUST: &str = "blockdust";

// Instead of: WorldPacketRewriter1_8.registerPackets/0 LEVEL_PARTICLES #7769ba74
pub(crate) fn particles(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let id = wrapper.read(INT)?;
    let mut name = usize::try_from(id).ok().and_then(|it| PARTICLES.get(it)).copied().unwrap_or("crit");
    wrapper.read(BOOLEAN)?; // Whether it is seen from far away
    let numbers = [(); 7].map(|_| wrapper.read(FLOAT));
    let count = wrapper.read(INT)?;
    let mut shown = name.to_owned();
    if [ITEM, BLOCK, DUST].contains(&name) {
        let id = wrapper.read(VAR_INT)?;
        let mut data = if name == ITEM { wrapper.read(VAR_INT)? } else { id / 4096 };
        let mut id = id % 4096;
        // The client doesn't know all of them
        if name == ITEM {
            let mut item = Item { id, amount: 1, data: data as i16, ..Item::default() };
            to_client(context, &mut item, false)?;
            (id, data) = (item.id, item.data.into());
        } else if let Some(other) = legacy_items::block(RULES, id, data)? {
            (id, data) = (other.id, other.data);
        }
        if matches!(id, 256..=422 | 2256..=2267) {
            name = ITEM;
        } else if matches!(id, 0..=164 | 170..=175) {
            if name == ITEM {
                name = BLOCK;
            }
        } else {
            wrapper.cancel();
            return Ok(());
        }
        shown = format!("{name}_{id}_{data}");
    }
    wrapper.write(STRING, shown);
    for number in numbers {
        wrapper.write(FLOAT, number?);
    }
    wrapper.write(INT, count);
    Ok(())
}

fn send_map(context: &mut Context<'_>, id: i32, content: Vec<u8>) -> Result<(), Error> {
    let mut packet = Wrapper::new(MAP_ITEM_DATA);
    packet.write(VAR_INT, id);
    packet.write(SHORT, content.len() as i16);
    packet.write(REMAINING_BYTES, content);
    context.send(packet)
}

// Instead of: WorldPacketRewriter1_8.registerPackets/0 MAP_ITEM_DATA #61bbab24
pub(crate) fn map(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    wrapper.cancel();
    let id = wrapper.read(VAR_INT)?;
    let scale = wrapper.read(BYTE)?;
    let count = wrapper.read(VAR_INT)?;
    java::check(count >= 0)?;
    let mut icons = vec![1];
    for _ in 0..count {
        icons.extend([wrapper.read(BYTE)?, wrapper.read(BYTE)?, wrapper.read(BYTE)?].map(|it| it as u8));
    }
    let columns = wrapper.read(UNSIGNED_BYTE)?;
    if columns > 0 {
        let [rows, x, z] = [wrapper.read(UNSIGNED_BYTE)?, wrapper.read(UNSIGNED_BYTE)?, wrapper.read(UNSIGNED_BYTE)?];
        let colors = wrapper.read(BYTE_ARRAY_PRIMITIVE)?;
        for column in 0..columns {
            let mut content = vec![0, (x + column) as u8, z as u8];
            for row in 0..rows {
                content.push(
                    *colors
                        .get(usize::try_from(i32::from(column) + i32::from(row) * i32::from(columns)).unwrap_or(usize::MAX))
                        .ok_or_else(java::thrown)?,
                );
            }
            send_map(context, id, content)?;
        }
    }
    // Without any too, as the client only forgets the old ones then
    send_map(context, id, icons)?;
    send_map(context, id, vec![2, scale as u8])
}

// Instead of: WorldPacketRewriter1_8.registerPackets/0 MAP_BULK_CHUNK #d573eb39
pub(crate) fn chunks(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    let mut chunks = wrapper.read(CHUNKS_1_8)?;
    chunks.iter_mut().try_for_each(|it| legacy_items::chunk(RULES, it))?;
    wrapper.write(&PACKED_CHUNKS, chunks);
    Ok(())
}

/// How far the client sees sparks
const DISTANCE: f64 = 16.0;

// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_8to1_7_6_10/task/WorldBorderUpdateTask.java
/// Sparks where a player is near the border of the world
// Instead of: WorldBorderUpdateTask.run/0 #184b0c73
pub(crate) fn border(context: &mut Context<'_>) -> Result<(), Error> {
    if !context.storage::<WorldBorderEmulator>()?.init {
        return Ok(());
    }
    let radius = world_border_emulator::get_size(context)? / 2.0;
    let WorldBorderEmulator { x: center_x, z: center_z, .. } = *context.storage::<WorldBorderEmulator>()?;
    let PlayerSessionStorage { pos_x, pos_y, pos_z, .. } = *context.storage::<PlayerSessionStorage>()?;
    // North, east, south and west
    for (mod_x, mod_z) in [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)] {
        let is_along_z = mod_x != 0.0;
        let (position, center, away) = if is_along_z {
            (pos_z, center_z, (center_x + radius * mod_x - pos_x).abs())
        } else {
            (pos_x, center_x, (center_z + radius * mod_z - pos_z).abs())
        };
        if away >= DISTANCE {
            continue;
        }
        let r = (DISTANCE * DISTANCE - away * away).sqrt();
        let mut min_h = (position - r).ceil();
        let mut max_h = (position + r).floor();
        let mut min_v = (pos_y - r).ceil();
        let max_v = (pos_y + r).floor();
        if min_h < center - radius {
            min_h = (center - radius).ceil();
        }
        if max_h > center + radius {
            max_h = (center + radius).floor();
        }
        if min_v < 0.0 {
            min_v = 0.0;
        }
        let (center_h, center_v) = ((min_h + max_h) / 2.0, (min_v + max_v) / 2.0);
        let (width, height) = ((max_h - min_h) / 2.5, (max_v - min_v) / 2.5);
        let mut packet = Wrapper::new(LEVEL_PARTICLES);
        packet.write(STRING, "fireworksSpark".to_owned());
        packet.write(FLOAT, if is_along_z { center_x + radius * mod_x } else { center_h } as f32);
        packet.write(FLOAT, center_v as f32);
        packet.write(FLOAT, if is_along_z { center_h } else { center_z + radius * mod_z } as f32);
        packet.write(FLOAT, if is_along_z { 0.0 } else { width } as f32);
        packet.write(FLOAT, height as f32);
        packet.write(FLOAT, if is_along_z { width } else { 0.0 } as f32);
        packet.write(FLOAT, 0.0);
        packet.write(INT, ((max_h - min_h) * (max_v - min_v) * 0.5).floor() as i32);
        context.send(packet)?;
    }
    Ok(())
}

/// The first team that somebody is in decides, and for some which one the player itself is in
// Instead of: ScoreboardTracker.isNametagHidden/1 #1fbacd83
pub(crate) fn is_nametag_hidden(context: &mut Context<'_>, username: &str) -> Result<bool, Error> {
    // Each name is looked for among the members of all teams, and a packet can name many, or the player itself many times
    const NAMES_PER_BYTE: usize = 8;
    let members: usize = context.storage::<ScoreboardTracker>()?.teams.values_mut().map(|it| it.len() + 1).sum();
    context.spend(32 + members / NAMES_PER_BYTE)?;
    let own_name = context.connection.username.clone();
    let known = context.storage::<ScoreboardTracker>()?;
    let team_of = |name: &str| known.teams.first_with(|members| members.iter().any(|it| it == name));
    let Some(team) = team_of(username) else { return Ok(false) };
    let own_team = || own_name.as_deref().and_then(team_of);
    Ok(match known.team_name_tag_visibilities.get(team).map(String::as_str) {
        Some("never") => true,
        Some("hideForOtherTeams") => own_team().is_some_and(|it| it != team),
        Some("hideForOwnTeam") => own_team() == Some(team) && own_name.as_deref() != Some(username),
        _ => false,
    })
}

/// The one for the color of the team, if there is one
// Instead of: ScoreboardTracker.getActiveSidebar/1 #57b189fb
pub(crate) fn active_sidebar(context: &mut Context<'_>, player: &str) -> Result<String, Error> {
    let color = scoreboard_tracker::get_player_team_color(context, player)?;
    let known = context.storage::<ScoreboardTracker>()?;
    let of_color = color.and_then(|it| known.color_dependent_sidebar.get(&it));
    Ok(of_color.or(known.color_independent_sidebar.as_ref()).cloned().unwrap_or_default())
}

// Instead of: ScoreboardPacketRewriter1_8.registerPackets/0 SET_OBJECTIVE #84296909
pub(crate) fn objective(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let mut name = wrapper.read(STRING)?;
    if java::length(&name) > 16 {
        name = java::substring(&name, 0, Some(16))?;
    }
    wrapper.write(STRING, name.clone());
    let mode = wrapper.read(BYTE)?;
    let known = context.storage::<ScoreboardTracker>()?;
    let is_there = known.objectives.contains(&name);
    if mode == 0 && is_there || matches!(mode, 1 | 2) && !is_there {
        wrapper.cancel();
        return Ok(());
    }
    if mode == 0 {
        known.objectives.add(name)?;
    } else if mode == 1 {
        if let Some(for_all) = known.color_independent_sidebar.clone() {
            let user = context.connection.username.clone().unwrap_or_default();
            let color = scoreboard_tracker::get_player_team_color(context, &user)?;
            let known = context.storage::<ScoreboardTracker>()?;
            if color.and_then(|it| known.color_dependent_sidebar.get(&it)) == Some(&name) {
                let mut packet = Wrapper::new(SET_DISPLAY_OBJECTIVE);
                packet.write(BYTE, 1);
                packet.write(STRING, for_all);
                context.send_later(packet);
            }
        }
        scoreboard_tracker::remove_objective(context, &name)?;
    }
    if matches!(mode, 0 | 2) {
        let title = wrapper.read(STRING)?;
        wrapper.write(STRING, if java::length(&title) > 32 { java::substring(&title, 0, Some(32))? } else { title });
        wrapper.read(STRING)?;
    } else {
        wrapper.write(STRING, String::new());
    }
    wrapper.write(BYTE, mode);
    Ok(())
}

/// Clients of 1.7 can't compress, so only the way to the server does it.
// Instead of: Protocol1_8To1_7_6_10.handleCompression/1 #1940f14c
pub(crate) fn compression(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    wrapper.cancel();
    let options = Options { bits: Options::COMPRESSION, compression_threshold: wrapper.read(VAR_INT)? };
    context.output(Output::ReadFromServer(options));
    context.output(Output::WriteToServer(options));
    Ok(())
}

/// `TrackingCompressionHandlerProvider` waits for the next packet to change what goes to the client. Here nothing has to be changed, as
/// [Output::ReadFromServer] is only about the server.
///
/// [Output::ReadFromServer]: crate::Output::ReadFromServer
// Instead of: Protocol1_8To1_7_6_10.transform/3 #d8eb430e
pub(crate) fn transform(_: &mut Wrapper<'_>, _: &mut Context<'_>, _: Direction, now: State) -> Result<Turn, Error> {
    Ok(Turn::Handle(now))
}
