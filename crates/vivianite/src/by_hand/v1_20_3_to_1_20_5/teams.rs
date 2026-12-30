use crate::generated::v1_20_3_to_1_20_5::protocol_storables1_20_5::ProtocolStorables1_20_5;
use crate::{Context, Error};

/// Nobody is in two teams. The generator doesn't know that a set and the map that it is in are used by turns.
// Instead of: ScoreboardTeamStorage.addPlayerToTeam/2 #a72fd874
pub(crate) fn add_player_to_team(context: &mut Context<'_>, team: &str, players: &[String]) -> Result<(), Error> {
    let this = &mut context.storage::<ProtocolStorables1_20_5>()?.scoreboard_teams;
    if !this.teams.contains(team) {
        return Ok(());
    }
    for team in this.teams.values_mut() {
        for player in players {
            team.remove(player.as_str());
        }
    }
    if let Some(team) = this.teams.get_mut(team) {
        for player in players {
            team.add(player.clone())?;
        }
    }
    Ok(())
}
