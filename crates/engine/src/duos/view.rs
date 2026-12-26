//! `duos_view_for` (#936 B23): a seat's own duel and its teammate's as their 1v1 views, and both teams' life;
//! enemy round data reads false and 0.

use crate::view_for::view_for;
use crate::wire::{DuosSeat, DuosSideLife, DuosTeamView, DuosView, PlayerView, Team};

use super::state::DuosState;

pub fn duos_view_for(state: &DuosState, seat: DuosSeat) -> DuosView {
    let mate = seat.teammate();
    let own = view_for(&state.duels[seat.duel()], seat.player());
    let teammate = view_for(&state.duels[mate.duel()], mate.player());
    duos_view_of(state, seat, own, teammate)
}

/// `duos_view_for` over the two duel views already built.
pub(crate) fn duos_view_of(
    state: &DuosState,
    seat: DuosSeat,
    own: PlayerView,
    teammate: PlayerView,
) -> DuosView {
    DuosView {
        seat,
        own,
        teammate,
        team: team_view(state, seat.team(), true),
        enemy: team_view(state, seat.team().other(), false),
        round: state.round,
        round_seats: state.round_seats.clone(),
        concede_offered_by: state.concede_offer[seat.team()],
        result: state.result.clone(),
    }
}

/// A team's life, plus the viewer's own round (B22, B63).
fn team_view(state: &DuosState, team: Team, own: bool) -> DuosTeamView {
    let seats = team.seats();
    let rules = state.teams[team].rules;
    DuosTeamView {
        team,
        pool: state.teams[team].pool,
        pool_cap: rules.pool_health,
        sides: seats.iter().map(|seat| side_life(state, *seat)).collect(),
        ended: seats.iter().map(|seat| own && has_ended(state, *seat)).collect(),
        passes_left: seats
            .iter()
            .map(|seat| if own { passes_left(state, *seat) } else { 0 })
            .collect(),
        pass_cost: rules.pass_cost,
    }
}

/// B13: a seat's own HP, 0 once spent.
fn side_life(state: &DuosState, seat: DuosSeat) -> DuosSideLife {
    let side = &state.duels[seat.duel()].players[seat.player()];
    let spent = side.duos.is_some_and(|life| life.spent);
    DuosSideLife {
        own: if spent { 0 } else { side.hero.health },
        spent,
    }
}

/// B5, B7: `seat` is its duel's round seat and has ended.
fn has_ended(state: &DuosState, seat: DuosSeat) -> bool {
    let duel = seat.duel();
    state.round > 0 && state.round_seats[duel] == seat && state.ended[duel]
}

/// B22: `seat`'s passes left this round.
fn passes_left(state: &DuosState, seat: DuosSeat) -> i32 {
    let duel = seat.duel();
    let made = if state.round_seats[duel] == seat {
        state.passes[duel]
    } else {
        0
    };
    (state.teams[seat.team()].rules.pass_cap - made).max(0)
}
