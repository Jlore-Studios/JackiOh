//! Unit views (§10.4) kept while the state stands still. Each is lent only for the very object the state
//! holds: an altered copy is worked out afresh.

use std::sync::OnceLock;

use crate::config::{BACKROW_ZONES, UNIT_ZONES};
use crate::layers::{SourceAt, UnitView};
use crate::state::{CardInstance, GameState};
use crate::wire::{PLAYER_IDS, PlayerId, Row, Zone};

const FIELD_ZONES: usize = PLAYER_IDS.len() * (UNIT_ZONES + BACKROW_ZONES) as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Held {
    Field(usize),
    Hand(PlayerId, usize),
    Graveyard(PlayerId, usize),
}

/// Where `state` holds `instance` itself, if a view is kept there.
pub(crate) fn held_at(state: &GameState, instance: &CardInstance) -> Option<Held> {
    match instance.zone {
        Zone::Field { player, row, lane } => {
            let index = usize::try_from(lane - 1).ok()?;
            let side = &state.players[player];
            let (standing, row_start) = match row {
                Row::Units => (side.units.get(index)?.as_ref()?.first(), 0),
                Row::Backrow => (side.backrow.get(index)?.as_ref(), UNIT_ZONES as usize),
            };
            let place = seat(player) * (FIELD_ZONES / PLAYER_IDS.len()) + row_start + index;
            std::ptr::eq(standing?, instance).then_some(Held::Field(place))
        }
        Zone::Hand { player } => {
            index_in(&state.players[player].hand, instance).map(|at| Held::Hand(player, at))
        }
        Zone::Graveyard { player } => {
            index_in(&state.players[player].graveyard, instance).map(|at| Held::Graveyard(player, at))
        }
        _ => None,
    }
}

fn seat(player: PlayerId) -> usize {
    match player {
        PlayerId::P1 => 0,
        PlayerId::P2 => 1,
    }
}

/// `instance`'s place in `cards`, when it is one of those very objects.
fn index_in(cards: &[CardInstance], instance: &CardInstance) -> Option<usize> {
    let past = std::ptr::from_ref(instance)
        .addr()
        .checked_sub(cards.as_ptr().addr())?;
    let at = past / size_of::<CardInstance>();
    std::ptr::eq(cards.get(at)?, instance).then_some(at)
}

type Kept = OnceLock<UnitView>;

type Pile = OnceLock<Box<[Kept]>>;

pub(crate) struct Views {
    field: [Kept; FIELD_ZONES],
    hands: [Pile; PLAYER_IDS.len()],
    graveyards: [Pile; PLAYER_IDS.len()],
    aura_sources: OnceLock<Vec<SourceAt>>,
}

impl Views {
    pub(crate) fn new() -> Views {
        Views {
            field: [const { OnceLock::new() }; FIELD_ZONES],
            hands: [const { OnceLock::new() }; PLAYER_IDS.len()],
            graveyards: [const { OnceLock::new() }; PLAYER_IDS.len()],
            aura_sources: OnceLock::new(),
        }
    }

    pub(crate) fn aura_sources(&self, walk: impl FnOnce() -> Vec<SourceAt>) -> &[SourceAt] {
        self.aura_sources.get_or_init(walk)
    }

    /// `instance`'s view, by `view` the first time, if it is kept.
    pub(crate) fn of(
        &self,
        state: &GameState,
        instance: &CardInstance,
        view: impl FnOnce() -> UnitView,
    ) -> Option<&UnitView> {
        let kept = match held_at(state, instance)? {
            Held::Field(place) => self.field.get(place)?,
            Held::Hand(player, at) => {
                empty_pile(&self.hands[seat(player)], &state.players[player].hand).get(at)?
            }
            Held::Graveyard(player, at) => {
                empty_pile(&self.graveyards[seat(player)], &state.players[player].graveyard).get(at)?
            }
        };
        match kept.get() {
            // Set after it is worked out: that may read other views.
            None => {
                let _ = kept.set(view());
            }
            Some(held) => debug_assert_eq!(*held, view(), "a state held still was changed"),
        }
        kept.get()
    }
}

fn empty_pile<'a>(pile: &'a Pile, cards: &[CardInstance]) -> &'a [Kept] {
    pile.get_or_init(|| cards.iter().map(|_| OnceLock::new()).collect())
}

/// The views of a state held still; `None` for any other, and for every copy.
#[derive(Default)]
pub struct StillViews(Option<Box<Views>>);

impl StillViews {
    pub(crate) fn kept(&self) -> Option<&Views> {
        self.0.as_deref()
    }
}

impl Clone for StillViews {
    fn clone(&self) -> StillViews {
        StillViews::default()
    }
}

impl PartialEq for StillViews {
    fn eq(&self, _other: &StillViews) -> bool {
        true
    }
}

impl std::fmt::Debug for StillViews {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StillViews")
    }
}

/// Keeps `state`'s unit views until it is copied or `stir`red, as a sink on it or `find_instance_mut` does.
pub fn hold_still(state: &mut GameState) {
    state.views = StillViews(Some(Box::new(Views::new())));
}

/// `state` for a search's reads.
pub fn held_still(mut state: GameState) -> GameState {
    crate::scripts::sync_fused_scripts(&mut state);
    crate::texts::index_texts(&mut state);
    hold_still(&mut state);
    state
}

/// Takes the views off a state about to change.
pub(crate) fn stir(state: &mut GameState) -> StillViews {
    std::mem::take(&mut state.views)
}
