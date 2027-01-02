//! R185: one concrete world consistent with what the seat knows. `redact` has already turned every hidden
//! card into a placeholder; this fills each with a real non-token definition of any set (R380), or of the
//! sets its side's deck is dealt from when the game names them (R4595000) or, failing that, its format's
//! sets (R6721000), drawn from what its own side has not shown (R2826000), shuffles the seat's own library, and gives the world a seed of its own.
//! Every draw comes from `rng` in a fixed order, so the same public state and rng give the same world.
//! The six steps are in
//! https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md

use indexmap::IndexSet;
use jackioh_engine::prelude::json_as;
use jackioh_engine::{
    CardDef, CardInstance, CatalogQueryArgs, CostOptions, GameState, PLAYER_IDS, PerPlayer, PlayerId,
    RevealAt, Rng, SecretChoice, SetAs, SetName, active_units_of, effective_cost, every_instance, query,
    scripts_for, unit_view,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::config::AI_DETERMINIZE;
use crate::observe::{HIDDEN_DEF_ID, minted_for_deck_of};

/// One def id, uniformly, from `pool` minus `seen` minus what this determinization already sampled; with
/// replacement from the whole pool once that is empty.
fn sample_def(
    pool: &[String],
    seen: &IndexSet<String>,
    sampled: &mut IndexSet<String>,
    rng: &mut Rng,
) -> String {
    let open: Vec<&String> = pool
        .iter()
        .filter(|id| !seen.contains(*id) && !sampled.contains(*id))
        .collect();
    if !open.is_empty() {
        let at = rng.int(open.len() as i32) as usize;
        let pick = open.get(at).map(|id| (*id).clone()).unwrap_or_default();
        sampled.insert(pick.clone());
        return pick;
    }
    any_def(pool, rng)
}

/// One def id of the whole pool, uniformly.
fn any_def(pool: &[String], rng: &mut Rng) -> String {
    let at = rng.int(pool.len() as i32) as usize;
    pool.get(at).cloned().unwrap_or_else(|| HIDDEN_DEF_ID.to_string())
}

/// A side's card pool as one determinization deals from it: `sample_def`'s draws with the cards still open
/// listed once, since a hand and two libraries draw dozens from thousands.
struct Deal<'a> {
    pool: &'a [String],
    open: Vec<&'a String>,
}

impl<'a> Deal<'a> {
    fn new(ground: &'a DetGround, side: PlayerId, sampled: &IndexSet<String>) -> Self {
        let pool = &ground.card_pool[side];
        let open = ground.unseen[side]
            .iter()
            .map(|at| &pool[*at])
            .filter(|id| !sampled.contains(*id))
            .collect();
        Self { pool, open }
    }

    /// `sample_def`; a pool lists an id once, so the one drawn closes by its place.
    fn draw(&mut self, rng: &mut Rng) -> String {
        if self.open.is_empty() {
            return any_def(self.pool, rng);
        }
        self.open.remove(rng.int(self.open.len() as i32) as usize).clone()
    }
}

fn is_placeholder(card: &CardInstance) -> bool {
    card.def_id == HIDDEN_DEF_ID
}

/// Every unit's shown Attack, Health and keywords, one string per unit.
fn shown_units(state: &GameState) -> String {
    PLAYER_IDS
        .into_iter()
        .flat_map(|player| {
            active_units_of(state, player)
                .into_iter()
                .map(|unit| {
                    let view = unit_view(state, unit);
                    let keywords = serde_json::to_string(&view.keywords).unwrap_or_default();
                    format!("{}:{}/{}/{}", unit.id, view.attack, view.max_health, keywords)
                })
                .collect::<Vec<String>>()
        })
        .collect::<Vec<String>>()
        .join("|")
}

/// Whether either face of a def projects an aura, which a face-down Trap does once set (R403).
fn has_aura(state: &GameState, def_id: &str) -> bool {
    let scripts = scripts_for(state, def_id);
    scripts.base.aura.is_some() || scripts.radiant.aura.is_some()
}

/// R762: the cost a trap of `def_id` would show in the zone `card` holds (R65, R351), without the number
/// `redact` parked on the placeholder.
fn cost_in(state: &GameState, card: &CardInstance, def_id: &str) -> i32 {
    let mut slot = card.clone();
    slot.def_id = def_id.to_string();
    slot.cost_override = None;
    effective_cost(state, &slot, CostOptions::default())
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct DeterminizeOptions {
    /// R762: a face-down card showing a cost takes a trap of that cost while one is unseen. Default true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub match_shown_cost: Option<bool>,
}

/// Where a face-down placeholder of one side sits: a backrow top, a card dormant under a backrow pile
/// (lane, depth), or a card in the resolving zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TrapSlot {
    Top(usize),
    /// R10742012: lying on a unit zone, at this depth of its pile.
    InUnits(usize, usize),
    Dormant(usize, usize),
    Resolving(usize),
}

fn slot_card(state: &GameState, side: PlayerId, slot: TrapSlot) -> Option<&CardInstance> {
    let player = &state.players[side];
    match slot {
        TrapSlot::Top(lane) => player.backrow.get(lane).and_then(|card| card.as_ref()),
        TrapSlot::InUnits(lane, depth) => player
            .units
            .get(lane)
            .and_then(Option::as_ref)
            .and_then(|pile| pile.get(depth)),
        TrapSlot::Dormant(lane, depth) => player
            .backrow_piles
            .as_ref()
            .and_then(|piles| piles.get(lane))
            .and_then(|pile| pile.get(depth)),
        TrapSlot::Resolving(at) => player.resolving.get(at),
    }
}

fn slot_card_mut(state: &mut GameState, side: PlayerId, slot: TrapSlot) -> Option<&mut CardInstance> {
    let player = &mut state.players[side];
    match slot {
        TrapSlot::Top(lane) => player.backrow.get_mut(lane).and_then(|card| card.as_mut()),
        TrapSlot::InUnits(lane, depth) => player
            .units
            .get_mut(lane)
            .and_then(Option::as_mut)
            .and_then(|pile| pile.get_mut(depth)),
        TrapSlot::Dormant(lane, depth) => player
            .backrow_piles
            .as_mut()
            .and_then(|piles| piles.get_mut(lane))
            .and_then(|pile| pile.get_mut(depth)),
        TrapSlot::Resolving(at) => player.resolving.get_mut(at),
    }
}

/// R783009, R1046: stamp a sampled card that may be set by its Cloaked (`cloakable`) as a set card
/// (`cloaked`, no timing), with no rng draw. Any other sampled card is a Trap or Field Trap, unstamped.
fn stamp_sampled_set_as(
    state: &mut GameState,
    side: PlayerId,
    slot: TrapSlot,
    cloakable: &[String],
    set_turn: i32,
) {
    let Some(def_id) = slot_card(state, side, slot).map(|card| card.def_id.clone()) else {
        return;
    };
    if !cloakable.contains(&def_id) {
        return;
    }
    let Some(card) = slot_card_mut(state, side, slot) else {
        return;
    };
    card.set_as = Some(SetAs {
        reveal: RevealAt::Cloaked,
        set_turn,
        echo: None,
        revealing: None,
    });
}

fn set_slot_def(state: &mut GameState, side: PlayerId, slot: TrapSlot, def_id: &str) {
    if let Some(card) = slot_card_mut(state, side, slot) {
        card.def_id = def_id.to_string();
    }
}

struct TrapSampler<'a> {
    trap_pool: &'a [String],
    aura_traps: &'a [String],
    shown: &'a str,
    match_shown_cost: bool,
}

impl TrapSampler<'_> {
    /// R602: whether the board would show every unit as it does now with `def_id` in this slot.
    fn agrees(&self, next: &mut GameState, side: PlayerId, slot: TrapSlot, def_id: &str) -> bool {
        set_slot_def(next, side, slot, def_id);
        let same = shown_units(next) == self.shown;
        set_slot_def(next, side, slot, HIDDEN_DEF_ID);
        same
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the slot, what it shows and the draw's running sets, each borrowed apart"
    )]
    fn trap_for(
        &self,
        next: &mut GameState,
        side: PlayerId,
        slot: TrapSlot,
        shown_cost: Option<i32>,
        seen: &IndexSet<String>,
        sampled: &mut IndexSet<String>,
        rng: &mut Rng,
    ) -> String {
        let open: Vec<String> = if self.aura_traps.is_empty() {
            self.trap_pool.to_vec()
        } else {
            let mut open: Vec<String> = Vec::new();
            for id in self.trap_pool {
                if !self.aura_traps.contains(id) || self.agrees(next, side, slot, id) {
                    open.push(id.clone());
                }
            }
            open
        };
        let pool: Vec<String> = if !open.is_empty() {
            open
        } else {
            self.trap_pool.to_vec()
        };
        // R762: the board shows this card's cost (R351), so a trap showing another is no world the seat could
        // be in; with no unseen trap of that cost left, the pool falls back.
        if self.match_shown_cost
            && let Some(shown_cost) = shown_cost
        {
            let board: &GameState = next;
            let priced: Vec<String> = match slot_card(board, side, slot) {
                Some(card) => pool
                    .iter()
                    .filter(|id| cost_in(board, card, id) == shown_cost)
                    .cloned()
                    .collect(),
                None => Vec::new(),
            };
            if priced
                .iter()
                .any(|id| !seen.contains(id) && !sampled.contains(id))
            {
                return sample_def(&priced, seen, sampled, rng);
            }
        }
        sample_def(&pool, seen, sampled, rng)
    }
}

/// `rng.int(2 ** 31)`, drawn by hand: 2³¹ is past `Rng::int`'s `i32`.
fn int_2_31(rng: &mut Rng) -> u64 {
    const N: f64 = 2_147_483_648.0;
    ((rng.next() * N).floor() as u64) % (N as u64)
}

fn query_ids(args: serde_json::Value) -> Vec<String> {
    let args: CatalogQueryArgs = json_as(args);
    query(&args).into_iter().map(|def| def.id.clone()).collect()
}

/// What a determinization reads off `public_state` before its first draw, identical for every one of a
/// decision (`det_ground`), so `decide` computes it once. A side's `cloakable` reads only the auras that
/// reach its own hand (R783007), so the other side's slots do not change it.
pub struct DetGround {
    /// R2826000: what each side has shown, in any zone.
    seen: PerPlayer<IndexSet<String>>,
    /// R2826000: whose shown cards each card of the seat's own library is sampled against, in order.
    own_library_sides: Vec<PlayerId>,
    aura_traps: Vec<String>,
    shown: String,
    cloakable: PerPlayer<Vec<String>>,
    slot_pool: PerPlayer<Vec<String>>,
    /// R4595000: each side's card pool: every set's, or the sets its deck is dealt from.
    card_pool: PerPlayer<Vec<String>>,
    /// Where in `card_pool` each card that side has not shown stands.
    unseen: PerPlayer<Vec<usize>>,
    /// R10374001: in Jlore Jlards, the cards of the opponent's deck the seat cannot see, by definition and face;
    /// None in any other game.
    unseen_deck: Option<Vec<crate::jlards::Owned>>,
}

/// The `DetGround` of a public state: step 2's `seen` and library sides, step 3's pools and aura baseline,
/// steps 4/5's card pool, all read before any sampling.
pub fn det_ground(public_state: &GameState, seat: PlayerId) -> DetGround {
    let opp = seat.opponent();
    if let Some(unseen) = crate::jlards::unseen_deck(public_state, opp) {
        return jlards_ground(public_state, seat, unseen);
    }
    let mut seen: PerPlayer<IndexSet<String>> = PerPlayer::default();
    // R446: a carrier's Unit counts too.
    for card in every_instance(public_state) {
        if !is_placeholder(card) {
            seen[card.owner].insert(card.def_id.clone());
        }
    }
    // R2826000, R73: a hidden card of the seat's library minted for the opponent's deck is the opponent's.
    let own_library_sides: Vec<PlayerId> = public_state.players[seat]
        .library
        .iter()
        .map(|card| {
            if minted_for_deck_of(public_state, opp, card) {
                opp
            } else {
                seat
            }
        })
        .collect();
    let trap_pool = query_ids(json!({ "type": jackioh_engine::catalog::TRAP_TYPES }));
    let every_set = query_ids(json!({ "excludeDefId": AI_DETERMINIZE.exclude_def_ids }));
    // R783009: a hidden backrow card may also be one set by its Cloaked: printed, or lent by an aura in that
    // side's hand now.
    let printed_cloaked = jackioh_engine::alt_play::printed_cloaked_def_ids();
    let mut cloakable: PerPlayer<Vec<String>> = PerPlayer::default();
    let mut slot_pool: PerPlayer<Vec<String>> = PerPlayer::default();
    let mut card_pool: PerPlayer<Vec<String>> = PerPlayer::default();
    let mut aura_candidates = trap_pool.clone();
    for side in PLAYER_IDS {
        // R4595000: a side whose deck is dealt from named sets holds only their non-token cards, in hand,
        // library and backrow alike; any other side, every set's. R6721000: a side naming none in a game
        // with a format is dealt from the format's sets, which the game states openly, so it names those.
        let named_sets: Option<Vec<SetName>> =
            match (&public_state.players[side].deck_sets, public_state.format) {
                (Some(sets), _) => Some(sets.clone()),
                (None, Some(format)) => Some(format.sets().to_vec()),
                (None, None) => None,
            };
        let (side_traps, side_printed, side_cards) = match &named_sets {
            Some(sets) => {
                let args: CatalogQueryArgs =
                    json_as(json!({ "set": sets, "excludeDefId": AI_DETERMINIZE.exclude_def_ids }));
                let named = query(&args);
                let ids = |keep: &dyn Fn(&CardDef) -> bool| -> Vec<String> {
                    named
                        .iter()
                        .filter(|def| keep(def))
                        .map(|def| def.id.clone())
                        .collect()
                };
                (
                    ids(&|def| jackioh_engine::catalog::TRAP_TYPES.contains(&def.type_)),
                    ids(&jackioh_engine::alt_play::prints_cloaked),
                    ids(&|_| true),
                )
            }
            None => (trap_pool.clone(), printed_cloaked.clone(), every_set.clone()),
        };
        // R1046: Knowledge Breaker Prime's and Paranoia's auras lend Cloaked to a hand's Units and Spells.
        let mut side_cloakable = side_printed;
        for id in jackioh_engine::alt_play::lent_cloaked_def_ids(public_state, side) {
            let in_deck = named_sets.is_none() || side_cards.contains(&id);
            if in_deck && !side_cloakable.contains(&id) {
                side_cloakable.push(id);
            }
        }
        for id in &side_traps {
            if !aura_candidates.contains(id) {
                aura_candidates.push(id.clone());
            }
        }
        let mut pool = side_traps;
        for id in &side_cloakable {
            if !pool.contains(id) {
                pool.push(id.clone());
            }
        }
        cloakable[side] = side_cloakable;
        slot_pool[side] = pool;
        card_pool[side] = side_cards;
    }
    // R602: aura_candidates is the trap pool, then what a named side adds (R4595000).
    let aura_traps: Vec<String> = aura_candidates
        .into_iter()
        .filter(|id| has_aura(public_state, id))
        .collect();
    let shown = if !aura_traps.is_empty() {
        shown_units(public_state)
    } else {
        String::new()
    };
    let mut unseen: PerPlayer<Vec<usize>> = PerPlayer::default();
    for side in PLAYER_IDS {
        unseen[side] = (0..card_pool[side].len())
            .filter(|at| !seen[side].contains(&card_pool[side][*at]))
            .collect();
    }
    DetGround {
        unseen,
        seen,
        own_library_sides,
        aura_traps,
        shown,
        cloakable,
        slot_pool,
        card_pool,
        unseen_deck: None,
    }
}

/// R10374001: `det_ground` in Jlore Jlards: the opponent's hidden cards are those of the deck its purchases show,
/// and one that count cannot explain is of the draft pool, as is a hidden card of the seat's own library.
fn jlards_ground(public_state: &GameState, seat: PlayerId, unseen: Vec<crate::jlards::Owned>) -> DetGround {
    let draft = crate::jlards::draft_ids(public_state);
    let traps = crate::jlards::trap_ids(public_state, &unseen);
    let aura_traps: Vec<String> = traps
        .iter()
        .filter(|id| has_aura(public_state, id))
        .cloned()
        .collect();
    let shown = if aura_traps.is_empty() {
        String::new()
    } else {
        shown_units(public_state)
    };
    // R783009: one of these is set by its Cloaked.
    let is_trap = |id: &&String| {
        jackioh_engine::find_def(Some(public_state), id)
            .is_some_and(|def| jackioh_engine::catalog::TRAP_TYPES.contains(&def.type_))
    };
    let cloaked: Vec<String> = traps.iter().filter(|id| !is_trap(id)).cloned().collect();
    let open: Vec<usize> = (0..draft.len()).collect();
    DetGround {
        seen: PerPlayer::default(),
        own_library_sides: vec![seat; public_state.players[seat].library.len()],
        aura_traps,
        shown,
        cloakable: PerPlayer::new(cloaked.clone(), cloaked),
        slot_pool: PerPlayer::new(traps.clone(), traps),
        card_pool: PerPlayer::new(draft.clone(), draft),
        unseen: PerPlayer::new(open.clone(), open),
        unseen_deck: Some(unseen),
    }
}

pub fn determinize(
    public_state: &GameState,
    seat: PlayerId,
    rng: &mut Rng,
    options: DeterminizeOptions,
) -> GameState {
    determinize_on(public_state, seat, rng, options, &det_ground(public_state, seat))
}

pub fn determinize_on(
    public_state: &GameState,
    seat: PlayerId,
    rng: &mut Rng,
    options: DeterminizeOptions,
    ground: &DetGround,
) -> GameState {
    let opp = seat.opponent();
    let mut next = public_state.clone();

    // Step 1: a stream the match never uses.
    next.seed = format!("ai:{}", int_2_31(rng));
    next.rng_cursor = 0;

    // Step 2: what each side has shown (`seen`) and been given so far (R2826000); a deck holds a card once
    // (§2.6).
    let seen = &ground.seen;
    let mut sampled: PerPlayer<IndexSet<String>> = PerPlayer::default();

    // Step 3: face-down backrow placeholders, in lane order, from the Trap and Field Trap pool. R602: a
    // face-down Trap's aura is live (R403), so a candidate whose aura would change any unit's shown stats
    // is not in the pool. R33, R448: a backrow or resolving card is hidden only while the opponent's, so
    // each is sampled as the opponent's (R2826000). A side's slot pool is the trap pool plus its cloakable
    // cards (R783009), cut to its deck's sets when named (R4595000).
    for side in [opp, seat] {
        let cloakable = &ground.cloakable[side];
        let sampler = TrapSampler {
            trap_pool: &ground.slot_pool[side],
            aura_traps: &ground.aura_traps,
            shown: &ground.shown,
            match_shown_cost: options.match_shown_cost.unwrap_or(true),
        };
        let mut slots: Vec<TrapSlot> = (0..next.players[side].backrow.len()).map(TrapSlot::Top).collect();
        for (lane, pile) in next.players[side].backrow_piles.iter().flatten().enumerate() {
            slots.extend((0..pile.len()).map(|depth| TrapSlot::Dormant(lane, depth)));
        }
        for (lane, pile) in next.players[side].units.iter().enumerate() {
            let depths = 0..pile.as_ref().map_or(0, Vec::len);
            slots.extend(depths.map(|depth| TrapSlot::InUnits(lane, depth)));
        }
        slots.extend((0..next.players[side].resolving.len()).map(TrapSlot::Resolving));
        for slot in slots {
            let Some(card) = slot_card(&next, side, slot) else {
                continue;
            };
            if !is_placeholder(card) {
                continue;
            }
            let set_turn = card.summoned_turn.unwrap_or(next.turn);
            // R762: a top card shows its cost (R351), as one beside a Unit does (R10742012); one beneath a pile
            // shows nothing (R447), so its placeholder holds none.
            let shown_cost = match slot {
                TrapSlot::Top(_) | TrapSlot::Dormant(..) | TrapSlot::InUnits(..) => card.cost_override,
                TrapSlot::Resolving(_) => None,
            };
            let def_id = sampler.trap_for(
                &mut next,
                side,
                slot,
                shown_cost,
                &seen[opp],
                &mut sampled[opp],
                rng,
            );
            set_slot_def(&mut next, side, slot, &def_id);
            stamp_sampled_set_as(&mut next, side, slot, cloakable, set_turn);
        }
    }

    // R10374001: in Jlore Jlards the opponent's hand and library are the rest of the deck its purchases show.
    if let Some(unseen) = &ground.unseen_deck {
        let mut unseen = unseen.clone();
        for def_id in &sampled[opp] {
            if let Some(at) = unseen.iter().position(|(unseen, _)| unseen == def_id) {
                unseen.remove(at);
            }
        }
        crate::jlards::deal_hidden(&mut next, opp, &unseen, rng);
    }

    // Step 4: the opponent's hand, then its library, in sorted order, from `card_pool` (R4595000).
    let mut theirs = Deal::new(ground, opp, &sampled[opp]);
    let side = &mut next.players[opp];
    for card in side.hand.iter_mut().chain(side.library.iter_mut()) {
        if is_placeholder(card) {
            card.def_id = theirs.draw(rng);
        }
    }
    // Step 5: the seat's own library, then shuffled. R2826000: a card minted for the opponent's deck (R73) is
    // sampled as in step 4; every other hidden card there is the seat's own (R312, R433).
    let mut own = Deal::new(ground, seat, &sampled[seat]);
    for (at, card) in next.players[seat].library.iter_mut().enumerate() {
        if is_placeholder(card) {
            let side = ground.own_library_sides.get(at).copied().unwrap_or(seat);
            let deal = if side == opp { &mut theirs } else { &mut own };
            card.def_id = deal.draw(rng);
        }
    }
    next.players[seat].library = rng.shuffle(&next.players[seat].library);

    // R865, the last draw: every dropped secret choice becomes one of the three, uniformly.
    if let Some(secrets) = next.secrets.as_mut() {
        for secret in secrets.iter_mut() {
            if secret.choice.is_none() {
                secret.choice = Some(SecretChoice::ALL[rng.int(3) as usize]);
            }
        }
    }

    next
}
