//! The AI's static evaluation (SPEC §9.9): hero health (concave, so the last points weigh most),
//! hero armor, board stats and keywords through §10.4's layers (a Defense-Position unit's attack at
//! a discount), cards in hand, library, the enemy's face damage next turn against our life and the
//! reverse (in a Duos duel own HP and the team's pool, R964000), and, late in the game, the turn cap.
//! #1086 prices what a side has banked in public state, #1224 what its coming refreshes will or will
//! not give, #1506 the cards dormant under its Stack piles, #1602 a Windfury unit's second attack, #2928
//! the cards a side may still play from its graveyard. The decision's root prices each Death the seat
//! can read by what it leaves behind (#2424; a Starship Piece's by the copy it fuses into, #2566; a
//! backrow card's, either side's, and a hand Field Spell's, #2687), each turn hook by one firing
//! (#2477, #2565; the start of the opponent's turn too, #2689), each Activate by one use (#2564; a
//! face-up backrow card's, #2603), each attack hook by the unit's next attack against its hookless
//! twin's (#2688), each Dormant card's wake trigger by its awakening against its hookless twin's
//! (#3064), each unevolved Evolve card by its evolution, counted by how close it stands (#4648), and each
//! unit's text that answers an event by the events the root stages, against its hookless twin's (#5247),
//! and the rest read them (`Prices`), counting a start-of-turn or end-of-turn firing
//! once for each time its controller's turn runs it (Meditative #9 Joint Filing's extra runs, #2689).
//! A passed line's Float is credited for what it took toward an own Float-discount card still out of
//! reach (`float_credit`, #3695). The Burn and Toxic still to come on a unit or a hero count by the ticks
//! they will deal (`afflicted`, `coming_hero_ticks`, R3822000). While a Feng Shui acts, the seat's next
//! face-up play counts by the verdict its last element gives it (`feng_shui_outlook`, R3951100). An own
//! dead Tradable card counts less than its price (`dead_in_hand`, R4154400), so does an own card that pays
//! Credits as a Resource does, Spice (`credits_card_discount`, R4440002), and a permanent a Living Bomb
//! destroys at its controller's next turn start as a Brittle 1 one (`plague_doomed`, R4154402).
//! It reads only what the seat may know or what a determinization sampled, and nothing here reads a
//! handicap or a difficulty (R180).

use std::panic::{AssertUnwindSafe, catch_unwind};

use indexmap::{IndexMap, IndexSet};
use jackioh_engine::afflictions::{Affliction, Riders};
use jackioh_engine::config::{
    BRITTLE_TICK, CALL_TO_CHAOS_RADIANT_EFFECTS, DUOS_OWN_HEALTH, DURABILITY_SPENT_OUT, FIRST_GRADE,
    HAND_CAP_MAX, HERO_HEALTH, JADE_ASCEND_AT, JADE_BEAUTY_AT, MAX_MANA, TUNE_HARMFUL_KEYWORDS,
    TUNE_STAT_TOTAL, TURN_CAP_PLAYER_TURNS,
};
use jackioh_engine::effects::{DELAYED_DESTROY_HOOK, DELAYED_DISCARD_HAND_HOOK};
use jackioh_engine::evolution::{can_evolve, evolve_now};
use jackioh_engine::float::float_cuts_in_hand;
use jackioh_engine::grants::has_end_of_turn_grant;
use jackioh_engine::multipliers::{Multiplied, extra_runs};
use jackioh_engine::state::GrantOn;
use jackioh_engine::{
    ActionBody, AltWinCondition, AttackHealth, AttackTarget, CardDef, CardInstance, CardType, CastOptions,
    CostOptions, DamageArgs, DamageTarget, EngineSink, FengShuiOutcome, GameEvent, GameEventType, GameState,
    Grant, HasHook, HookArgs, HookName, Keyword, KeywordKind, ModifierExpiry, ModifierKind, NumberedKey,
    PLAYER_IDS, ParamBetter, Phase, PlayerId, PlayerState, Position, Rng, Row, SandboxOp, SeatOutcome,
    SettleOptions, Slumber, SpawnZone, Tag, TriggerHolder, TriggerZone, UnitView, Zone, ZoneName,
    acting_with_flag, active_brittle_count, active_units_of, acts_to_awaken, animated_with_stats, armor_of,
    attack_restriction, attacks_per_turn, awaken_card, backrow_is_public, board_totals, brittle_due_by,
    burn_on, cannot_attack, card_at, card_keywords, card_type_of_face, cast_card, converts_to,
    credit_lapsing, damage_pool_of, deal_damage, death_hook_of, effective_cost, effective_life, exit_mark,
    face_of, find_def, find_instance, find_instance_mut, first_entry_zone, flags_of, freed_by_tribute,
    frozen_next_turn, gauntlet_acts, giga, has_keyword, heal_multiplier_of, hero_armor_of, hero_burn_of,
    hero_toxic_of, hull_def_of, in_hole, is_asleep, is_dormant_starship, is_extra_turn_card, is_giga,
    is_locked, is_open, is_sick, is_slumbering, is_standing_unit, is_starship_piece, is_temporary_card,
    is_tradable, lasting_text_dormant, left_field_after, legal_actions, lost_refreshes_left,
    modifier_is_live, new_instance, outcome_for, owed_mana_of, own_cost, params_of,
    pays_credits_like_a_resource, pierces, pile_at, plague_on, playable_from_graveyard, query_cost,
    queue_hook, reborn_body_of, reset_instance, riders_of, script_of, settle, slots_of,
    start_slumber_on_field, stats_with_buffs, stays_sick, stolen_mana_crystals_of, subsystems,
    sync_fused_scripts, takes_move, takes_strike_back, toxic_on, tribute_cost_of, trigger_holders_with_hook,
    unit_damage_cap, unit_has, unit_view, units_on_field_of, why_sandbox_refused, with_pool_hold,
    yard_at_turn_start,
};
use serde::{Deserialize, Serialize};

use crate::candidates::{Side, action_key, blow, cleaved_neighbours_with, side_of};
use crate::config::{
    AI_ACTIVATION_PROBE_NODES, AI_AFFLICTION_TICKS, AI_ATTACK_HOOK_PROBE_NODES, AI_AWAKEN_PROBE_NODES,
    AI_DEATH_PROBE_NODES, AI_EVAL, AI_EVOLVE_PROBE_NODES, AI_FENG_SHUI_ROCK, AI_FRAGILE_KEPT_HEALTH,
    AI_HAND_ACTIVATION_PROBE_NODES, AI_INFINITE_MANA_MIN_FREED, AI_LOCKED_PLAYS, AI_PIECE_GRANT_PROBE_NODES,
    AI_PLAGUE_BOMBS, AI_PROMPT_ACTIVATION_PROBE_NODES, AI_SEARCH, AI_TAXED_PLAYS, AI_TRADED_UNFREED,
    AI_TRIGGER_PROBE_DAMAGE, AI_TRIGGER_PROBE_NODES, AI_TRIGGER_PROBE_SPELL, AI_TRIGGER_PROBE_UNIT,
    AI_TURN_HOOK_PROBE_NODES, EvalWeights,
};
use crate::reply::{Known, answered_activation, hidden_card_ids};
use crate::simulate::{create_sub_counter, events_surcharge, note_sim_panic, simulate};
use crate::types::NodeCounter;

/// The life `player` started the game with, where the hero value and `closing` are anchored (R964000):
/// HERO_HEALTH in a 1v1 game; in a Duos duel the seat's own HP and its team's pool at its cap (§13.4;
/// every team's own HP is DUOS_OWN_HEALTH, §13.7). Both teams' life is public (§13.6).
pub fn starting_life(state: &GameState, player: PlayerId) -> i32 {
    match state.players[player].duos {
        Some(life) => DUOS_OWN_HEALTH + life.pool_cap,
        None => HERO_HEALTH,
    }
}

/// A hero's life (`effective_life`, R964000), concave: heroHealth × sqrt(h × start), `start` its
/// `starting_life`, so a full hero is worth its life: 30 in a 1v1 game.
fn hero_value(health: i32, start: i32, w: &EvalWeights) -> f64 {
    if health <= 0 {
        return -w.win;
    }
    w.hero_health * (f64::from(health) * f64::from(start)).sqrt()
}

/// §4.4 step 8: what healing `player`'s hero by `amount` is worth on `hero_value`'s curve, the more the
/// lower its life, its healing multiplier included (R1180003). A hero's heal has no cap (§6.3).
pub(crate) fn heal_worth(state: &GameState, player: PlayerId, amount: i32, w: &EvalWeights) -> f64 {
    let life = effective_life(state, player);
    if amount <= 0 || life <= 0 {
        return 0.0;
    }
    let start = starting_life(state, player);
    let healed = amount.saturating_mul(heal_multiplier_of(state, player));
    hero_value(life.saturating_add(healed), start, w) - hero_value(life, start, w)
}

/// E8, R413: whether a heal of `player`'s hero is replaced by Pierce damage, the read-only half of
/// `replacements::healing_replaced`: a live `HealToDamage` modifier on any other player (R169, both
/// seats see it), or a face-up `heal_to_damage` card on any other player's side (`acting_with_flag`
/// drops face-down traps per R33/R1487000, so a hidden converter stays unmodeled).
pub(crate) fn heal_converted(state: &GameState, player: PlayerId) -> bool {
    PLAYER_IDS
        .into_iter()
        .filter(|other| *other != player)
        .any(|other| {
            state.players[other].mods.iter().any(|modifier| {
                matches!(modifier.kind, ModifierKind::HealToDamage { .. })
                    && modifier_is_live(state, modifier)
            }) || acting_with_flag(state, other, |flags| flags.heal_to_damage)
        })
}

/// §10.8, R33, R686: whether `seat` may read this backrow card, by the rule `view_for` reads
/// (`backrow_is_public`). A placeholder never is, and is asked first: the rule reads the definition.
fn readable_by(state: &GameState, card: &CardInstance, seat: PlayerId) -> bool {
    find_def(Some(state), &card.def_id).is_some() && backrow_is_public(state, card, seat)
}

/// B3.3: the share of itself a card keeps under its Brittle count (`active_brittle_count`), 1 with none.
fn brittle_share(card: &CardInstance, w: &EvalWeights) -> f64 {
    match active_brittle_count(card) {
        None => 1.0,
        Some(count) => 1.0 - w.brittle_discount / f64::from(count.max(1)),
    }
}

/// R4154402: whether a Living Bomb (`AI_PLAGUE_BOMBS`) lies in either backrow at all, the cheap test
/// `plague_doomed` and the move order ask before anything else.
pub(crate) fn plague_bomb_on_field(state: &GameState) -> bool {
    PLAYER_IDS.into_iter().any(|player| {
        state.players[player]
            .backrow
            .iter()
            .flatten()
            .any(|card| AI_PLAGUE_BOMBS.contains(&card.def_id.as_str()))
    })
}

/// R4154402, R400: whether a Living Bomb will destroy `card`, a permanent, at the start of its controller's
/// next turn: it carries a Plague Counter (`plague_on`), it is not Indestructible (R46), and a card of
/// `AI_PLAGUE_BOMBS` holds the hook that fires then where the engine's trigger queue would find it
/// (`trigger_holders_with_hook`: face-up, its text on, the face that prints the hook), the start-of-turn
/// hook of one its controller holds (the base face's) or the start-of-the-opponent's-turn hook of one the
/// other side holds (either face's). Each destroys every permanent with a Plague Counter that the player
/// whose turn starts controls. Plague Counters are public (R471) and so is a face-up Living Bomb.
pub fn plague_doomed(state: &GameState, card: &CardInstance) -> bool {
    if plague_on(card) <= 0
        || !plague_bomb_on_field(state)
        || unit_has(state, card, KeywordKind::Indestructible)
    {
        return false;
    }
    let bomb_holds = |hook: HookName, side: PlayerId| {
        trigger_holders_with_hook(state, hook, Some(side))
            .into_iter()
            .any(|holder| {
                matches!(holder.zone, TriggerZone::Backrow | TriggerZone::Field)
                    && AI_PLAGUE_BOMBS.contains(&holder.card.def_id.as_str())
            })
    };
    bomb_holds(HookName::StartOfTurn, card.controller)
        || bomb_holds(HookName::StartOfOpponentTurn, card.controller.opponent())
}

/// R4154402: the share of itself a permanent keeps while a Living Bomb will destroy it at the start of its
/// controller's next turn (`plague_doomed`): Brittle 1's (`brittle_discount`), since a crumble comes at that
/// same stage. 1 otherwise, and 1 at a zero `brittle_discount` (the frozen baseline's), which reads nothing.
fn plague_share(state: &GameState, card: &CardInstance, w: &EvalWeights) -> f64 {
    if w.brittle_discount == 0.0 || !plague_doomed(state, card) {
        return 1.0;
    }
    1.0 - w.brittle_discount
}

/// Whether the unit may attack at all: no "Can't attack" keyword, no E35 status bars it, it is
/// not Frozen through its controller's next turn (R1174000: one that thaws at this turn's cleanup
/// swings next turn), and, with `w.kept_sick_read`, its own text does not keep it sick then without
/// Rush or Charge (`kept_sick_bars`, R5745000).
pub(crate) fn can_swing(state: &GameState, unit: &CardInstance, view: &UnitView, w: &EvalWeights) -> bool {
    !has_keyword(&view.keywords, KeywordKind::CantAttack)
        && !cannot_attack(state, unit)
        && !frozen_next_turn(state, unit)
        && !kept_sick_bars(state, unit, view, w, false)
}

/// R5745000: with `w.kept_sick_read`, whether a Unit its own text keeps summoning sick (`stays_sick`,
/// R5237004) is barred from an attack on its controller's next turn: any without Rush or Charge, and one at a
/// hero (`at_hero`) with Rush alone (§6.1).
pub(crate) fn kept_sick_bars(
    state: &GameState,
    unit: &CardInstance,
    view: &UnitView,
    w: &EvalWeights,
    at_hero: bool,
) -> bool {
    if !w.kept_sick_read || !stays_sick(state, unit) {
        return false;
    }
    !(has_keyword(&view.keywords, KeywordKind::Charge)
        || (!at_hero && has_keyword(&view.keywords, KeywordKind::Rush)))
}

/// R845, §2.2: every turn start, an extra turn's too, numbers the next turn (`state.turn`). The player not
/// on turn starts at the next number; the player on turn at the one after the other player's turn.
const NEXT_START_TURNS: i32 = 1;
const OWN_NEXT_START_TURNS: i32 = 2;

/// R3793000: whether the unit's own Brittle tick destroys it before its controller's next attacks:
/// its count in force is at most one tick (`BRITTLE_TICK`; a count at 0 crumbles at its tick too), that
/// tick is due (`brittle_due_by`) at the controller's next start, and it is not Indestructible (R46). With
/// `on_turn_swings` the player on turn still has this turn's attacks to come, after this turn's tick, so
/// none of its units crumbles first. An extra turn owed to the player on turn starts as its turn ends
/// (R846). One owed to the other player only puts a start later, and a tick due earlier is due later too,
/// so it is left out: it can only leave a doomed unit counted, as before.
pub(crate) fn crumbles_before_swing(
    state: &GameState,
    unit: &CardInstance,
    view: &UnitView,
    on_turn_swings: bool,
) -> bool {
    if !active_brittle_count(unit).is_some_and(|count| count <= BRITTLE_TICK)
        || has_keyword(&view.keywords, KeywordKind::Indestructible)
    {
        return false;
    }
    let on_turn = state.active == unit.controller;
    if on_turn && on_turn_swings {
        return false;
    }
    let owes_extra = state.players[unit.controller].extra_turns.unwrap_or(0) > 0;
    let wait = if on_turn && !owes_extra {
        OWN_NEXT_START_TURNS
    } else {
        NEXT_START_TURNS
    };
    brittle_due_by(unit, state.turn + wait)
}

/// R4065000: whether the first tick of the unit's own Burn and Toxic (`tick_damage`, as `afflicted` reads it:
/// Burn meets its Armor, Toxic pierces it, its own cap holds each hit and an unspent Divine Shield negates the
/// first) destroys it at the start of its controller's next turn, before that turn's attacks, with no body
/// back that may attack at once: every start of its controller's turns ticks (`afflictions::tick_at_turn_start`,
/// R3540001), so no turn number is asked. An Indestructible unit takes none. With `on_turn_swings` the player
/// on turn still has this turn's attacks to come, after this turn's tick, as in `crumbles_before_swing`. With
/// `w.pool_and_conversion_read`, its side's damage pools meet the tick refilled, as `afflicted` reads them
/// (R4064000). An unspent Reborn brings its body back summoning sick (R83) when the Toxic tick at its
/// controller's turn start kills it, which keeps it out unless the body has Charge, or Rush when `at_hero` is
/// false; a Burn that kills it alone ticks at the end of the turn under way (R4154000), so its body is back
/// before that turn starts and swings. Either way a body that swings counts, at the unit's own reads, as before.
/// A Fragile unit falls to a tick that deals it 1 or more (`tick_destroys`, R5236010).
pub(crate) fn afflicted_before_swing(
    state: &GameState,
    unit: &CardInstance,
    view: &UnitView,
    on_turn_swings: bool,
    at_hero: bool,
    w: &EvalWeights,
) -> bool {
    let (burn, toxic) = (burn_on(unit), toxic_on(unit));
    if (burn == 0 && toxic == 0)
        || has_keyword(&view.keywords, KeywordKind::Indestructible)
        || (on_turn_swings && state.active == unit.controller)
    {
        return false;
    }
    let shielded = has_keyword(&view.keywords, KeywordKind::DivineShield);
    let pool = refilled_pool(state, unit.controller, w);
    let cap = unit_damage_cap(state, unit);
    let mut shield = shielded;
    let (taken, _) = tick_damage(view, cap, burn, toxic, &mut shield, pool);
    if !tick_destroys(view, taken) {
        return false;
    }
    if !has_keyword(&view.keywords, KeywordKind::Reborn) {
        return true;
    }
    // R4154000: a Burn the tick at the end of the turn under way kills brings the Reborn body back before its
    // controller's next turn starts, so it is not summoning sick then and swings, the hero included.
    let mut shield = shielded;
    let (burned, _) = tick_damage(view, cap, burn, 0, &mut shield, pool);
    if tick_destroys(view, burned) {
        return false;
    }
    let (_, body) = reborn_return(state, unit, w);
    !(has_keyword(&body.keywords, KeywordKind::Charge)
        || (!at_hero && has_keyword(&body.keywords, KeywordKind::Rush)))
}

/// R1124, R4065001: whether a hit from `unit` exiles the Unit it damages, read as `damage.rs`'s step 7 reads
/// it (`exiles_on_damage`, Meditative #72 The Banisher), when `w.exile_on_damage_read` is on.
pub(crate) fn exiles_what_it_damages(state: &GameState, unit: &CardInstance, w: &EvalWeights) -> bool {
    w.exile_on_damage_read && flags_of(state, unit).exiles_on_damage == Some(true)
}

/// R49: a unit with Deft, read through the layers, in Defense Position. Its switch to Attack spends
/// only the switch's exertion, so it can switch and still attack in the same turn.
pub(crate) fn deft_in_defense(view: &UnitView) -> bool {
    view.position == Position::Def && has_keyword(&view.keywords, KeywordKind::Deft)
}

/// R2424000, R2687000, R4024000: what a unit's or a backrow card's Death leaves its controller, as a
/// decision's root priced it (`death_prices`), and the card it prices: its definition, its face, its
/// granted Deaths, its stat override (Trigor's Death reads its base stats) and its controller, so the same
/// card the search moves or makes later reads the same price. The controller is in the key since each
/// copy's Death lands on a different board; a copy that changes sides reads no price until a root probes
/// it there.
#[derive(Clone, Debug, PartialEq)]
pub struct DeathPrice {
    pub def_id: String,
    pub radiant: bool,
    pub grants: Vec<Grant>,
    pub stats_override: Option<AttackHealth>,
    pub controller: PlayerId,
    pub price: f64,
}

impl DeathPrice {
    /// The price `card` would hold, at 0 until it is probed.
    fn key(card: &CardInstance) -> Self {
        Self {
            def_id: card.def_id.clone(),
            radiant: card.radiant,
            grants: card.grants.clone().unwrap_or_default(),
            stats_override: card.stats_override,
            controller: card.controller,
            price: 0.0,
        }
    }

    fn is_for(&self, card: &CardInstance) -> bool {
        self.def_id == card.def_id
            && self.radiant == card.radiant
            && self.stats_override == card.stats_override
            && self.grants.as_slice() == card.grants.as_deref().unwrap_or_default()
            && self.controller == card.controller
    }
}

/// R2424000, R2566000: whether `card`'s death leaves its controller something to price: a live Death
/// (`death_hook_of`, a unit's or a backrow card's, R2687000: a Vanilla card has none), or, while it is
/// a Starship Piece (`is_starship_piece`: the keyword through the layers, face-up), the copy its death
/// fuses into its owner's Starship (R1852000).
fn leaves_behind(state: &GameState, card: &CardInstance) -> bool {
    death_hook_of(state, card).is_some() || is_starship_piece(state, card)
}

/// R2424000, R2687000: what `unit`'s death, a unit's or a backrow card's, leaves its controller, by
/// `prices`, while it leaves something (`leaves_behind`, R2566000). 0 where `prices` has no entry and at
/// a zero `death` weight.
fn death_price(state: &GameState, unit: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    if w.death == 0.0 {
        return 0.0;
    }
    let price = prices
        .deaths
        .iter()
        .find(|entry| entry.is_for(unit))
        .map(|entry| entry.price);
    match price {
        Some(price) if leaves_behind(state, unit) => price,
        _ => 0.0,
    }
}

/// R5436000: the End of turn abilities `card` was granted (FvH #79 Post Human Aesthetist's, R5237006), in
/// the order granted, by which a turn-hook price tells a granted copy from a bare one (`TurnHookPrice`). A
/// granted Death changes no turn hook, so it is left out. An iterator, so `TurnHookPrice::is_for`, which
/// every unit score runs, allocates nothing.
fn end_of_turn_grants(card: &CardInstance) -> impl Iterator<Item = &Grant> {
    card.grants
        .iter()
        .flatten()
        .filter(|grant| grant.on == Some(GrantOn::EndOfTurn))
}

/// R2477000, R2565000, R2689000, R4024000, R5436000: what one firing of a card's turn hooks gives its
/// controller, as a decision's root priced it (`turn_hook_prices`), and the card it prices: its definition,
/// its face, its granted End of turn abilities (`end_of_turn_grants`) and its controller, so the same card
/// the search moves or sets later reads the same price. The grants are in the key since a granted copy
/// fires more than a bare copy of the same card, as `DeathPrice` keeps its grants; the controller since
/// each copy's hooks fire on a different board, as `ActivationPrice`'s is.
#[derive(Clone, Debug, PartialEq)]
pub struct TurnHookPrice {
    pub def_id: String,
    pub radiant: bool,
    /// R5436000: the End of turn abilities the card held when it was priced (`end_of_turn_grants`).
    pub grants: Vec<Grant>,
    pub controller: PlayerId,
    pub price: f64,
    /// R2689000: what one firing of its start-of-the-opponent's-turn hook gives its controller, which no
    /// turn-hook multiplier repeats (R821); `price` is its start-of-turn and end-of-turn hooks'.
    pub opponent_turn: f64,
}

impl TurnHookPrice {
    fn key(card: &CardInstance) -> Self {
        Self {
            def_id: card.def_id.clone(),
            radiant: card.radiant,
            grants: end_of_turn_grants(card).cloned().collect(),
            controller: card.controller,
            price: 0.0,
            opponent_turn: 0.0,
        }
    }

    fn is_for(&self, card: &CardInstance) -> bool {
        self.def_id == card.def_id && self.same_but_def(card)
    }
}

impl HullKeyed for TurnHookPrice {
    fn def_id(&self) -> &str {
        &self.def_id
    }

    fn same_but_def(&self, card: &CardInstance) -> bool {
        self.radiant == card.radiant
            && self.controller == card.controller
            && self.grants.iter().eq(end_of_turn_grants(card))
    }
}

/// R5156000: a root price keyed by a card's definition, which a Starship hull's fuse rewrites
/// (R3539004): its definition, and every other part of its key (`same_but_def`).
trait HullKeyed {
    fn def_id(&self) -> &str;
    fn same_but_def(&self, card: &CardInstance) -> bool;
}

/// R5156000: the entry of `entries` priced for `card`: the one keyed by its exact definition first, and
/// for a Starship hull holding fused pieces (a definition `hull_def_of` maps to another, R3539004) that
/// none keys, the first whose definition maps to the same hull, its other keys alike. So a shipyard whose
/// piece fused in at a turn start the reply played (`simulate_reply`) still reads the prices its root
/// probed for it in hand or on the field. Every other card reads its exact entry or none.
fn priced_entry<'a, T: HullKeyed>(state: &GameState, entries: &'a [T], card: &CardInstance) -> Option<&'a T> {
    let exact = |entry: &&T| entry.def_id() == card.def_id && entry.same_but_def(card);
    if let Some(entry) = entries.iter().find(exact) {
        return Some(entry);
    }
    card.starship.as_ref()?;
    let hull = hull_def_of(state, &card.def_id);
    if hull == card.def_id {
        return None;
    }
    entries
        .iter()
        .find(|entry| entry.same_but_def(card) && hull_def_of(state, entry.def_id()) == hull)
}

/// R2424000, R2477000, R2564000, R2688000, R3064000, R4648000, R5247000: the prices a decision's root
/// probed, passed by reference from `decide` through the search to every scorer that reads them, and in a
/// Duos duel the pool's coming loss (R4188000), and each side's crystals an infinite-mana card frees it (R5413000).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prices {
    pub deaths: Vec<DeathPrice>,
    pub turn_hooks: Vec<TurnHookPrice>,
    pub activations: Vec<ActivationPrice>,
    pub attack_hooks: Vec<AttackHookPrice>,
    pub awakenings: Vec<AwakenPrice>,
    /// R4648000: what one run of each unevolved Evolve card's text gives, and its road there.
    pub evolutions: Vec<EvolvePrice>,
    /// R5247000: what one of each event the root stages gives through each unit's text that answers it.
    pub triggers: Vec<TriggerPrice>,
    /// R4188000: in a Duos duel, the deciding seat and what the enemy board of its teammate's duel is
    /// about to take off the team's shared pool next round (`duos_pool_loss`). None in every 1v1 decision.
    pub pool_loss: Option<(PlayerId, i32)>,
    /// R5413000: each side's crystals an infinite-mana card frees it (`infinite_mana_freed`), read once on the
    /// decision's probe world, so no line's own plays move them. Empty outside a decision, where
    /// `infinite_mana_worth` reads them off the state it scores.
    pub infinite_freed: Vec<(PlayerId, f64)>,
}

impl Prices {
    /// No price: what every call outside a decision reads (the probes, the baselines, the tools).
    pub const NONE: &'static Prices = &Prices {
        deaths: Vec::new(),
        turn_hooks: Vec::new(),
        activations: Vec::new(),
        attack_hooks: Vec::new(),
        awakenings: Vec::new(),
        evolutions: Vec::new(),
        triggers: Vec::new(),
        pool_loss: None,
        infinite_freed: Vec::new(),
    };

    /// R4188000: the pool's coming loss when `seat` is the seat it was read for, else 0. The evaluation
    /// also scores the opponent with the decision's prices (reply.rs `judged`, simulate.rs's answerer).
    pub fn pool_loss_of(&self, seat: PlayerId) -> i32 {
        match self.pool_loss {
            Some((owner, loss)) if owner == seat => loss,
            _ => 0,
        }
    }

    /// R5413000: the crystals an infinite-mana card frees `player` as the decision's root read them, None
    /// outside a decision.
    pub fn infinite_freed_of(&self, player: PlayerId) -> Option<f64> {
        self.infinite_freed
            .iter()
            .find(|(of, _)| *of == player)
            .map(|(_, freed)| *freed)
    }
}

/// R2477000, R2689000: whether the face `card` runs has a start-of-turn, an end-of-turn or a
/// start-of-the-opponent's-turn hook (`script_of`: a Vanilla card has none). The printed text alone: an
/// End of turn another card granted it is `runs_turn_hook`'s (R5436000).
fn has_turn_hook(state: &GameState, card: &CardInstance) -> bool {
    let script = script_of(state, card);
    script.start_of_turn.is_some() || script.end_of_turn.is_some() || script.start_of_opponent_turn.is_some()
}

/// R5436000: whether `card` runs a turn hook: one its face prints (`has_turn_hook`), or an End of turn
/// another card granted it (`has_end_of_turn_grant`), which the engine runs as the holder's own
/// (`end_of_turn_hook_of`, R5237006).
fn runs_turn_hook(state: &GameState, card: &CardInstance) -> bool {
    has_turn_hook(state, card) || has_end_of_turn_grant(card)
}

/// R2477000, R2689000, R5436000: what `card`'s turn hooks give its controller, by `prices`, while it runs
/// one (`runs_turn_hook`: one its face prints, or an End of turn it was granted, R5237006): its
/// start-of-turn and end-of-turn firing once for each time its controller's turn runs those hooks, 1 + the
/// turn-hook multiplier's extra runs for that controller on `state` (`extra_runs`, floored at 0 as
/// `queue_hooks_in_trigger_order` floors it; Meditative #9 Joint Filing, R820, R821), so a line that
/// removes the multiplier reads the lost firings, and its start-of-the-opponent's-turn firing once, which
/// no multiplier repeats (R821). A granted End of turn takes the multiplier as the holder's own hooks do,
/// since the engine runs it as one of them. 0 where `prices` has no entry and at a zero `turn_hook` weight.
fn turn_hook_price(state: &GameState, card: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    if w.turn_hook == 0.0 {
        return 0.0;
    }
    let Some(entry) = priced_entry(state, &prices.turn_hooks, card) else {
        return 0.0;
    };
    if !runs_turn_hook(state, card) {
        return 0.0;
    }
    let runs = 1 + extra_runs(state, card.controller, Multiplied::TurnHooks).max(0);
    entry.price * f64::from(runs) + entry.opponent_turn
}

/// R2564000, R2603000: what one use of a card's Activate gives its controller, as a decision's root priced
/// it (`activation_prices`), and the card it prices: its definition, its face, its controller and the
/// power it holds (R4197000), so the same card the search moves or makes later reads the same price. The
/// controller is in the key since each copy aims at a different board.
#[derive(Clone, Debug, PartialEq)]
pub struct ActivationPrice {
    pub def_id: String,
    pub radiant: bool,
    pub controller: PlayerId,
    /// R4197000: the power the card held when it was priced (`memory.power`, R43), since #98 Heroic
    /// Power's Activate is its power's; `None` for every other card.
    pub power: Option<String>,
    pub price: f64,
}

impl ActivationPrice {
    /// The price `card` would hold, at 0 until it is probed.
    fn key(card: &CardInstance) -> Self {
        Self {
            def_id: card.def_id.clone(),
            radiant: card.radiant,
            controller: card.controller,
            power: held_power(card).map(str::to_string),
            price: 0.0,
        }
    }

    fn is_for(&self, card: &CardInstance) -> bool {
        self.def_id == card.def_id && self.same_but_def(card)
    }
}

impl HullKeyed for ActivationPrice {
    fn def_id(&self) -> &str {
        &self.def_id
    }

    fn same_but_def(&self, card: &CardInstance) -> bool {
        self.radiant == card.radiant
            && self.controller == card.controller
            && self.power.as_deref() == held_power(card)
    }
}

/// R4197000, R43: the power `card` holds, which only #98 Heroic Power writes; `None` for every other card.
fn held_power(card: &CardInstance) -> Option<&str> {
    card.memory
        .get(subsystems::POWER_KEY)
        .and_then(serde_json::Value::as_str)
}

/// R2688000: what a unit's next attack gives its controller through its "when this attacks" and
/// "after this attacks" hooks, as a decision's root priced it (`attack_hook_prices`), keyed as
/// `ActivationPrice` is, its controller included since each copy attacks a different board.
pub type AttackHookPrice = ActivationPrice;

/// R2564000, R2603000: what one use of `unit`'s Activate gives its controller, by `prices`, while it has
/// an ability to use (`abilities_of`: a Vanilla card has none) and, with Durability, a use left to spend on it
/// (`durability_left`, R5223001: at 0 its Activates are refused and a Unit stands on, R5236001, so it reads no
/// use even under the price its root gave a copy with uses left). 0 with `Prices::NONE`, for a card its root
/// did not price, and at a zero `activation` weight (no reading).
fn activation_price(state: &GameState, unit: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    keyed_price(state, w.activation, &prices.activations, unit, || {
        !subsystems::abilities_of(state, unit).is_empty()
            && subsystems::durability_left(state, unit).is_none_or(|left| left > DURABILITY_SPENT_OUT)
    })
}

/// The price `entries` hold for `unit` (`priced_entry`, R5156000) while `live` says its face still earns
/// it: 0 at a zero `weight` (no reading), for a card its root did not price, and for one whose face earns
/// it no more.
fn keyed_price(
    state: &GameState,
    weight: f64,
    entries: &[ActivationPrice],
    unit: &CardInstance,
    live: impl FnOnce() -> bool,
) -> f64 {
    if weight == 0.0 {
        return 0.0;
    }
    match priced_entry(state, entries, unit) {
        Some(entry) if live() => entry.price,
        _ => 0.0,
    }
}

/// R2688000: whether the face `card` runs has a "when this attacks" or an "after this attacks" hook
/// (`script_of`: a Vanilla or Dormant card has none). Frenzy is none (R4799002): the hookless twin holds
/// it too and frenzies as the unit does, so the probe could not measure it; the Taunt walk reads it.
fn has_attack_hook(state: &GameState, card: &CardInstance) -> bool {
    let script = script_of(state, card);
    script.when_attacks.is_some() || script.after_attack.is_some()
}

/// R2688000: what `unit`'s next attack gives its controller through its attack hooks, by `prices`,
/// while its face has one (`has_attack_hook`). 0 with `Prices::NONE`, for a card its root did not
/// price, and at a zero `attack_hook` weight (no reading).
fn attack_hook_price(state: &GameState, unit: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    keyed_price(state, w.attack_hook, &prices.attack_hooks, unit, || {
        has_attack_hook(state, unit)
    })
}

/// R3064000: what a Dormant card's awakening gives its controller through its "When this awakens"
/// trigger, as a decision's root priced it (`awaken_prices`), keyed as `ActivationPrice` is, its
/// controller included since each copy wakes onto a different board.
pub type AwakenPrice = ActivationPrice;

/// R3064000: whether the face `card` runs has a trigger on `awakened` (§6.2 "When this awakens",
/// `when_this_awakens`; `script_of`: a Vanilla card has none). A Dormant card's script is its own: only
/// its triggers' registration waits for its awakening (R1839000).
fn has_wake_trigger(state: &GameState, card: &CardInstance) -> bool {
    script_of(state, card)
        .triggers
        .iter()
        .any(|trigger| trigger.on.contains(&GameEventType::Awakened))
}

/// R3064000: what `unit`'s awakening gives its controller through its wake trigger, by `prices`, while
/// its face has one (`has_wake_trigger`). 0 with `Prices::NONE`, for a card its root did not price, and
/// at a zero `awaken` weight (no reading).
fn awaken_price(state: &GameState, unit: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    keyed_price(state, w.awaken, &prices.awakenings, unit, || {
        has_wake_trigger(state, unit)
    })
}

/// R5247000: what the events a unit's text answers give its controller, as a decision's root priced them
/// (`trigger_prices`), keyed as `ActivationPrice` is, its controller included since each copy answers on a
/// different board.
pub type TriggerPrice = ActivationPrice;

/// R5247000: the events the root stages for a unit whose text answers one (`trigger_prices`), each once,
/// from where its controller stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Staged {
    /// A vanilla Unit summoned on its controller's side.
    SummonedOwn,
    /// A vanilla Unit summoned on the other side.
    SummonedEnemy,
    /// A Unit destroyed on its controller's side.
    DestroyedOwn,
    /// A Unit destroyed on the other side.
    DestroyedEnemy,
    /// A vanilla Unit cast by its controller's opponent (a cast is a play, R70).
    PlayedUnit,
    /// A Spell cast Vanilla by its controller's opponent.
    PlayedSpell,
    /// The unit itself takes `AI_TRIGGER_PROBE_DAMAGE`.
    Hit,
}

impl Staged {
    const ALL: [Staged; 7] = [
        Self::SummonedOwn,
        Self::SummonedEnemy,
        Self::DestroyedOwn,
        Self::DestroyedEnemy,
        Self::PlayedUnit,
        Self::PlayedSpell,
        Self::Hit,
    ];

    /// The event types its staging emits that a trigger may name: a play's `cardPlayed` and, once the card
    /// resolves, its `cardResolved` (§10.5 steps 4 and 7), which most "after … plays" text answers.
    fn answers(self) -> &'static [GameEventType] {
        match self {
            Self::SummonedOwn | Self::SummonedEnemy => &[GameEventType::Summoned],
            Self::DestroyedOwn | Self::DestroyedEnemy => &[GameEventType::Destroyed],
            Self::PlayedUnit | Self::PlayedSpell => &[GameEventType::CardPlayed, GameEventType::CardResolved],
            Self::Hit => &[GameEventType::Damage],
        }
    }

    /// The side the staged card arrives on, dies on or is played by, for the unit's `controller`.
    fn side(self, controller: PlayerId) -> PlayerId {
        match self {
            Self::SummonedOwn | Self::DestroyedOwn | Self::Hit => controller,
            Self::SummonedEnemy | Self::DestroyedEnemy | Self::PlayedUnit | Self::PlayedSpell => {
                controller.opponent()
            }
        }
    }
}

/// R5247000: whether the face `card` runs has a trigger on an event `staged` emits (`script_of`: a Vanilla
/// or Dormant card has none).
fn answers_staged(state: &GameState, card: &CardInstance, staged: Staged) -> bool {
    script_of(state, card)
        .triggers
        .iter()
        .any(|trigger| staged.answers().iter().any(|event| trigger.on.contains(event)))
}

/// R5247000: the events the root stages for `card`, those its triggers answer, in `Staged::ALL`'s order;
/// none for a card that can still evolve (`can_evolve`), which R4648000 prices, its trigger being its
/// Event road.
fn staged_events_of(state: &GameState, card: &CardInstance) -> Vec<Staged> {
    if can_evolve(state, card) {
        return Vec::new();
    }
    Staged::ALL
        .into_iter()
        .filter(|staged| answers_staged(state, card, *staged))
        .collect()
}

/// R5247000: whether the root stages any event for `card` (`staged_events_of`), building nothing.
fn has_staged_trigger(state: &GameState, card: &CardInstance) -> bool {
    !can_evolve(state, card)
        && Staged::ALL
            .into_iter()
            .any(|staged| answers_staged(state, card, staged))
}

/// R5247000: what the events `unit`'s text answers give its controller, by `prices`, while its face still
/// answers one the root stages (`has_staged_trigger`). 0 with `Prices::NONE`, for a card its root did not
/// price, and at a zero `trigger` weight (no reading).
fn trigger_price(state: &GameState, unit: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    keyed_price(state, w.trigger, &prices.triggers, unit, || {
        has_staged_trigger(state, unit)
    })
}

/// R4648000: how the root read an Evolve card's road to evolving (`evolve_condition`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvolveCondition {
    /// "Evolves when all your Unit zones are full" (S+ #2 Lone Drifter).
    ZonesFull,
    /// "… your hand has at least N (0) Cost cards" (C+ #49 Jay Fungus): N. The seat's own cards only.
    FreeCards(i32),
    /// A health condition: "… this falls below half health" (S+ #27 Gargantuar).
    Damage,
    /// Every other road: its own trigger, a Stack, or a hand the seat cannot see.
    Event,
}

/// R4648000: what one run of an unevolved card's Evolve text gives its controller, as a decision's root
/// priced it (`evolve_prices`), and how the root read its road there, keyed by its definition, its face and
/// its controller, the controller since each copy evolves onto a different board.
#[derive(Clone, Debug, PartialEq)]
pub struct EvolvePrice {
    pub def_id: String,
    pub radiant: bool,
    pub controller: PlayerId,
    pub price: f64,
    pub condition: EvolveCondition,
}

impl EvolvePrice {
    /// The price `card` would hold, at 0 until it is probed.
    fn key(card: &CardInstance) -> Self {
        Self {
            def_id: card.def_id.clone(),
            radiant: card.radiant,
            controller: card.controller,
            price: 0.0,
            condition: EvolveCondition::Event,
        }
    }

    fn is_for(&self, card: &CardInstance) -> bool {
        self.def_id == card.def_id && self.radiant == card.radiant && self.controller == card.controller
    }
}

/// R3551000: what a free card costs, the cost C+ #49 Jay Fungus counts.
const FREE_COST: i32 = 0;

/// R4648000: the health the root's damage probe (`evolve_condition`) leaves a unit on.
const PROBE_HEALTH: i32 = 1;

/// R4648000: the share of `player`'s unit zones that are no room (`is_empty`, so a zone a GIGA covers or
/// the slash voided counts as full, as S+ #2 Lone Drifter reads it); 0 with none.
fn zones_filled(state: &GameState, player: PlayerId) -> f64 {
    let slots = slots_of(player, Row::Units);
    if slots.is_empty() {
        return 0.0;
    }
    let filled = slots
        .iter()
        .filter(|slot| !jackioh_engine::is_empty(state, **slot))
        .count();
    filled as f64 / slots.len() as f64
}

/// R3551000: how many of `player`'s hand cards cost (0) now.
fn free_cards_held(state: &GameState, player: PlayerId) -> i32 {
    let held = state.players[player]
        .hand
        .iter()
        .filter(|card| effective_cost(state, card, CostOptions::default()) == FREE_COST)
        .count();
    i32::try_from(held).unwrap_or(i32::MAX)
}

/// R4648000: how close `unit` stands to evolving by the road its root read (`condition`), from 0 to 1:
/// the share of its side's unit zones filled, of the (0) Cost cards its hand holds of those it needs, or of
/// its health lost (under ½ until "below half health" holds, so a hit toward it never looks cheap), and
/// `evolve_event_share` when it waits on an event.
fn evolve_closeness(
    state: &GameState,
    unit: &CardInstance,
    view: &UnitView,
    condition: EvolveCondition,
    w: &EvalWeights,
) -> f64 {
    let share = match condition {
        EvolveCondition::ZonesFull => zones_filled(state, unit.controller),
        EvolveCondition::FreeCards(need) => {
            f64::from(free_cards_held(state, unit.controller)) / f64::from(need.max(1))
        }
        EvolveCondition::Damage if view.max_health > 0 => {
            f64::from(view.max_health - view.health) / f64::from(view.max_health)
        }
        EvolveCondition::Damage => 0.0,
        EvolveCondition::Event => w.evolve_event_share,
    };
    share.clamp(0.0, 1.0)
}

/// R4648000, R3536003: what `unit`'s coming evolution gives its controller, by `prices`, while it can still
/// evolve (`can_evolve`): one run's price, once for each time its Evolve text would run now (1 + its
/// controller's evolution multiplier's extra runs, floored at 0), times how close it stands
/// (`evolve_closeness`). 0 with `Prices::NONE`, for a card its root did not price, and at a zero `evolve`
/// weight (no reading).
fn evolve_price(
    state: &GameState,
    unit: &CardInstance,
    view: &UnitView,
    w: &EvalWeights,
    prices: &Prices,
) -> f64 {
    if w.evolve == 0.0 {
        return 0.0;
    }
    let Some(entry) = prices.evolutions.iter().find(|entry| entry.is_for(unit)) else {
        return 0.0;
    };
    if !can_evolve(state, unit) {
        return 0.0;
    }
    let runs = 1 + extra_runs(state, unit.controller, Multiplied::Evolutions).max(0);
    entry.price * f64::from(runs) * evolve_closeness(state, unit, view, entry.condition, w)
}

/// R3540001: what one turn-start tick of `burn` and then `toxic` deals `view`'s unit, its own `cap` holding
/// each hit (R2179005), and whether it spent the unit's Divine Shield: Burn's hit meets its Armor and Toxic's
/// pierces it, an unspent `shield` negates the first hit it meets (and is spent), and its side's damage pools,
/// with `pool` left at the tick (`refilled_pool`, R4064000), soak what they can of each hit. One reading for
/// the worth (`afflicted`, R3822000) and the threat (`afflicted_before_swing`, R4065000).
fn tick_damage(
    view: &UnitView,
    cap: Option<i32>,
    burn: i32,
    toxic: i32,
    shield: &mut bool,
    pool: i32,
) -> (i32, bool) {
    let mut taken: i32 = 0;
    let mut popped = false;
    let mut left = pool;
    for (amount, piercing) in [(burn, false), (toxic, true)] {
        if amount <= 0 {
            continue;
        }
        if *shield {
            *shield = false;
            popped = true;
            continue;
        }
        let hit = if piercing {
            amount
        } else {
            amount.saturating_sub(view.armor).max(0)
        };
        taken = taken.saturating_add(soaked(&mut left, cap.map_or(hit, |cap| hit.min(cap))));
    }
    (taken, popped)
}

/// R3822000: `value`, a unit's worth inside its Brittle share, less what its Burn and Toxic will deal it
/// over the next `AI_AFFLICTION_TICKS` ticks, up to the health that worth counts (`counted_health`), and the share the unit keeps: 1, or `1 − unit_doomed / n`
/// when the nth tick kills it (`tick_destroys`: a Fragile unit's first tick that deals it anything, R5236010).
/// Each tick is Burn's hit, the first tick alone, since a Burn hits once at the end of the turn and is gone
/// (R4154000, `burning_at`), then Toxic's at its controller's turn start (R3540001); an unspent Divine Shield
/// negates the first (its worth goes), Armor meets Burn's and Toxic pierces it, the unit's own cap holds
/// both (R2179005), and an Indestructible unit takes none. With `w.pool_and_conversion_read`, its side's
/// damage pools soak what they can of each tick's hits, refilled at the turn start before it (R4064000);
/// each unit is read alone, as if no other tick had spent them first. Nothing is read with no counter or
/// both weights at 0.
fn afflicted(
    state: &GameState,
    unit: &CardInstance,
    view: &UnitView,
    value: f64,
    w: &EvalWeights,
) -> (f64, f64) {
    let (burn, toxic) = (burn_on(unit), toxic_on(unit));
    if (burn == 0 && toxic == 0)
        || (w.unit_affliction == 0.0 && w.unit_doomed == 0.0)
        || has_keyword(&view.keywords, KeywordKind::Indestructible)
    {
        return (value, 1.0);
    }
    let cap = unit_damage_cap(state, unit);
    let pool = refilled_pool(state, unit.controller, w);
    let mut shield = has_keyword(&view.keywords, KeywordKind::DivineShield);
    let mut spent = 0.0;
    let mut taken: i32 = 0;
    let mut share = 1.0;
    for tick in 1..=AI_AFFLICTION_TICKS {
        let burning = burning_at(burn, tick);
        let (hit, popped) = tick_damage(view, cap, burning, toxic, &mut shield, pool);
        if popped {
            spent = w.keyword.divine_shield;
        }
        taken = taken.saturating_add(hit);
        if tick_destroys(view, taken) {
            share = 1.0 - w.unit_doomed / f64::from(tick);
            break;
        }
    }
    let lost = spent + w.health * f64::from(taken).min(counted_health(view, w));
    (value - w.unit_affliction * lost, share)
}

/// R5223001: the health `unit_worth` counts on `view`'s unit, at most what its ticks can take of it in `afflicted`:
/// its health, less what `keyword.fragile` takes off a Fragile unit's points past its first (`fragile_points`),
/// so the health a Fragile unit's worth already leaves out is not taken off again.
fn counted_health(view: &UnitView, w: &EvalWeights) -> f64 {
    let health = f64::from(view.health.max(0));
    if !has_keyword(&view.keywords, KeywordKind::Fragile) {
        return health;
    }
    health + w.keyword.fragile * f64::from(fragile_points(&view.keywords, view.health))
}

/// R5236010: whether ticks that have dealt `view`'s unit `taken` in all destroy it: `taken` reaches its health,
/// or it is Fragile (through the layers) and `taken` is 1 or more, since any damage that lowers a Fragile Unit's
/// Health destroys it, a Burn's or a Toxic's tick with no source too (§4.4 step 7). `taken` is what is left past
/// the shield, the Armor, the cap and the pools (`tick_damage`), so a tick they take whole leaves it standing,
/// as in the engine; an Indestructible unit's ticks are never read. The death is the doomed share's, and
/// `afflicted`'s `lost` takes what the ticks deal only up to the health the worth counts (`counted_health`).
fn tick_destroys(view: &UnitView, taken: i32) -> bool {
    taken >= view.health || (taken > 0 && has_keyword(&view.keywords, KeywordKind::Fragile))
}

/// R4154000: the Burn the `tick`th projected tick deals: the whole count on the first, since a Burn hits
/// once at the end of the turn and is then removed, and none after it.
fn burning_at(burn: i32, tick: i32) -> i32 {
    if tick == 1 { burn } else { 0 }
}

/// One unit's worth on the board: its stats through the layers and its keywords (AI_EVAL), Spell
/// Damage per point, `activation` of one use of its Activate (R2564000), `trigger` of what the events its
/// text answers give (R5247000) and, while it may attack, `attack_hook` of its attack hooks (R2688000), and
/// `evolve` of its coming evolution by how close it stands (R4648000), all discounted by its Brittle count
/// and by its Burn and Toxic (R3822000); then `death` of what its Death leaves behind (R2424000) and
/// `turn_hook` of one firing of its turn hooks (R2565000).
pub fn unit_worth(state: &GameState, unit: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    let view = unit_view(state, unit);
    let weights = &w.keyword;
    let mut value = w.health * f64::from(view.health) + w.armor_point * f64::from(view.armor);
    let swings = can_swing(state, unit, &view, w);
    if swings {
        // §4.1: a Defense-Position unit strikes back in full but cannot attack until a switch spends its
        // exertion, so only part of its attack counts; a Deft unit keeps it all (R49, `deftDefenseAttacks`).
        let deft = w.deft_defense_attacks && deft_in_defense(&view);
        let share = if view.position == Position::Def && !deft {
            w.defense_attack_share
        } else {
            1.0
        };
        value += w.attack * f64::from(view.attack) * share;
    }
    value = with_keywords(value, &view.keywords, view.health, w);
    // §4.1: Defense Position's Taunt and Armor +1 are the position's, not the unit's: their worth is the
    // damage they soak, which `face_threat` and the reply already count, so here they count for only
    // `positionGrants`. `defenseOwnTauntKept` keeps a unit's own Taunt in full and discounts Armor only
    // when it is on the body.
    if view.position == Position::Def {
        let taunts = has_keyword(&view.keywords, KeywordKind::Taunt);
        if !w.defense_own_taunt_kept {
            if taunts {
                value -= (1.0 - w.position_grants) * (weights.taunt + w.armor_point);
            }
        } else {
            if taunts && !has_keyword(&card_keywords(state, unit), KeywordKind::Taunt) {
                value -= (1.0 - w.position_grants) * weights.taunt;
            }
            if view.armor > 0 {
                value -= (1.0 - w.position_grants) * w.armor_point;
            }
        }
    }
    // R2564000: what one use of its Activate gives, inside the Brittle share: a crumbled card has no
    // coming uses.
    value += w.activation * activation_price(state, unit, w, prices);
    // R2688000: what its attack hooks give, inside the Brittle share too, and only while it may attack.
    if swings {
        value += w.attack_hook * attack_hook_price(state, unit, w, prices);
    }
    // R5247000: what the events its text answers give, inside the Brittle share too: a crumbled card answers
    // nothing more. Not gated on `swings`: a unit that cannot attack still answers them.
    value += w.trigger * trigger_price(state, unit, w, prices);
    // R4648000: what its coming evolution gives, by how close it stands, inside the Brittle share: a
    // crumbled card never evolves.
    value += w.evolve * evolve_price(state, unit, &view, w, prices);
    // §10.1: the counters on the card are worth their own, outside the Brittle share — Fed Fauci's Plague
    // Counters are mana it already banked. R2424000: so is what its Death leaves, since Brittle's end is a
    // death too. R2565000: and what one firing of its turn hooks gives, a firing that harms it a debt.
    // R3822000: less what its Burn and Toxic will deal it; a unit a tick kills keeps the smaller of that
    // share and its Brittle one, both ends coming at the same stage.
    // R4154402: a unit a Living Bomb destroys at its controller's next turn start keeps Brittle 1's share
    // too, the smallest counting, and its Plague Counters, the destroy waiting, bank it nothing.
    let (value, doom) = afflicted(state, unit, &view, value, w);
    let plague = plague_share(state, unit, w);
    let counters = if plague < 1.0 {
        0.0
    } else {
        w.plague_counter * f64::from(unit.counters.plague.unwrap_or(0))
    };
    value * brittle_share(unit, w).min(doom).min(plague)
        + counters
        + w.death * death_price(state, unit, w, prices)
        + w.turn_hook * turn_hook_price(state, unit, w, prices)
}

/// B3.4, R65: the crystals the card's own `costMod` moves its cost by (`own_cost`, floored at 0 as a
/// price is): +1 for a Degrade's dearer card, −1 for an Upgrade's cheaper one, 0 for an X-cost card.
fn cost_shift(state: &GameState, card: &CardInstance) -> i32 {
    if card.cost_mod == 0 {
        return 0;
    }
    match own_cost(state, card) {
        None => 0,
        Some(own) => own.max(0) - (own - card.cost_mod).max(0),
    }
}

/// R5246000, B3.4, R386: the open Nerfs on a hand `card`, each a step what was written on it made it worse
/// for its holder: a crystal its `costMod` made it dearer (`cost_shift`; any price hike written on the card
/// alike, R65), a `TUNE_STAT_TOTAL` or part of one of stats its attack and health together stand below its
/// face, a keyword it lost that is not harmful or a harmful one it gained (a Nerf's Crater, R2657005), and a
/// step a numbered keyword, its X or a declared number moved the worse way (more is better for all but
/// Tribute; a declared number by its `better`). What an Upgrade wrote counts none, and cancels a Nerf on the
/// same number. A secret Nerf (`hidden_nerfs`, R1845000) is never read, and a card with no definition (a
/// placeholder) carries none.
fn hand_nerfs(state: &GameState, card: &CardInstance) -> i32 {
    if (card.cost_mod == 0 && card.tuning.is_none()) || find_def(Some(state), &card.def_id).is_none() {
        return 0;
    }
    let dearer = cost_shift(state, card).max(0);
    let Some(tuning) = &card.tuning else {
        return dearer;
    };
    let below = (tuning.attack.unwrap_or(0) + tuning.health.unwrap_or(0))
        .min(0)
        .unsigned_abs();
    let stats = below.div_ceil(TUNE_STAT_TOTAL.unsigned_abs()) as i32;
    let harmful = |kind: KeywordKind| TUNE_HARMFUL_KEYWORDS.contains(&kind);
    let lost = tuning
        .remove_keywords
        .iter()
        .flatten()
        .filter(|kind| !harmful(**kind))
        .count() as i32;
    let gained = tuning
        .add_keywords
        .iter()
        .flatten()
        .filter(|keyword| harmful(keyword.kind()))
        .count() as i32;
    let worse = |steps: i32, more_is_worse: bool| {
        if more_is_worse {
            steps.max(0)
        } else {
            (-steps).max(0)
        }
    };
    let x: i32 = tuning
        .x
        .iter()
        .flatten()
        .map(|(key, steps)| worse(*steps, key.as_str() == NumberedKey::Tribute.as_str()))
        .sum();
    let params = if tuning.numbers.is_some() {
        params_of(state, &card.def_id)
    } else {
        Vec::new()
    };
    let numbers: i32 = tuning
        .numbers
        .iter()
        .flatten()
        .map(|(key, steps)| {
            let down = params
                .iter()
                .any(|param| param.key == *key && param.better == ParamBetter::Down);
            worse(*steps, down)
        })
        .sum();
    dearer + stats + lost + gained + x + numbers
}

/// R3695000: a passed line's Float of `float`, at `w.float_discount` a crystal, for each crystal it took
/// off an own "Float reduces cost" card while that still cost more than the seat's crystals
/// (`mana.max`, never the handicap, R180). Read after the turn ended, when the cut is on the card's
/// `costMod`, so `own_cost + cut` is its cost before. None for an X-cost card.
pub fn float_credit(state: &GameState, seat: PlayerId, float: i32, w: &EvalWeights) -> f64 {
    if w.float_discount == 0.0 || float <= 0 {
        return 0.0;
    }
    let crystals = state.players[seat].mana.max;
    let nearer: i32 = float_cuts_in_hand(state, seat, float)
        .into_iter()
        .filter_map(|(card, cut)| {
            let before = own_cost(state, card)? + cut;
            Some((before - crystals).clamp(0, cut))
        })
        .sum();
    w.float_discount * f64::from(nearer)
}

/// #1143: a Unit's worth off its own stats and keywords by the weights `unit_worth` reads a view with,
/// none of the field's layers, position or damage.
fn face_worth(attack: i32, health: i32, keywords: &[Keyword], w: &EvalWeights) -> f64 {
    let mut value = w.health * f64::from(health) + w.armor_point * f64::from(armor_of(keywords));
    if !has_keyword(keywords, KeywordKind::CantAttack) {
        value += w.attack * f64::from(attack);
    }
    with_keywords(value, keywords, health, w)
}

/// `value` with each keyword's weight added, in the order the keywords stand, and Spell Damage's by its n.
/// Fragile's is no flat worth (R5223001): it is taken once for each point of `health` past
/// `AI_FRAGILE_KEPT_HEALTH`, as a share of `w.health`, since any hit that damages a Fragile unit destroys it
/// (R5236010), and not at all on an Indestructible unit, which that hit does not destroy (R69).
fn with_keywords(mut value: f64, keywords: &[Keyword], health: i32, w: &EvalWeights) -> f64 {
    for keyword in keywords {
        if let Some(weight) = w.keyword.of(keyword.kind()) {
            value += match keyword {
                Keyword::Fragile => weight * w.health * f64::from(fragile_points(keywords, health)),
                _ => weight,
            };
        }
        if let Keyword::SpellDamage { n } = keyword {
            value += w.spell_damage * f64::from(*n);
        }
    }
    value
}

/// R5223001: the points of `health` a Fragile unit holds past `AI_FRAGILE_KEPT_HEALTH`, none on an
/// Indestructible one (R69).
fn fragile_points(keywords: &[Keyword], health: i32) -> i32 {
    if has_keyword(keywords, KeywordKind::Indestructible) {
        return 0;
    }
    health.saturating_sub(AI_FRAGILE_KEPT_HEALTH).max(0)
}

/// #1143: what the face an own hand card will enter with is worth over its printed base face
/// (`face_worth`): the running face (§5.2) with the buffs and tuning it carries onto the field (§10.4
/// layers 1 and 4, `stats_with_buffs`) and its own keywords, granted ones included (`card_keywords`).
/// 0 unless both its faces are Units (B2.7: a face may print its own type). R5224003: at the share of it
/// the card keeps once it lands (`landing_share`), since a face that enters Dormant waits with it.
fn face_uplift(state: &GameState, card: &CardInstance, def: &CardDef, w: &EvalWeights) -> f64 {
    let unit = |radiant| card_type_of_face(state, &card.def_id, radiant) == CardType::Unit;
    if !unit(false) || !unit(true) {
        return 0.0;
    }
    let stats = stats_with_buffs(state, card);
    let entering = face_worth(stats.attack, stats.max_health, &card_keywords(state, card), w);
    let base = &def.base;
    let printed = face_worth(
        base.attack.unwrap_or(0),
        base.health.unwrap_or(0),
        &base.keywords,
        w,
    );
    (entering - printed) * landing_share(state, card, w)
}

/// R5224003: the share of its awake worth a hand card keeps once it lands: R2380000's `slumber_share` of
/// the countdown it would enter Dormant with (`start_slumber_on_field` on a copy, its declared `dormant`
/// read, R386), or all of it when it would not enter Dormant.
fn landing_share(state: &GameState, card: &CardInstance, w: &EvalWeights) -> f64 {
    let mut landed = card.clone();
    start_slumber_on_field(state, &mut landed, true);
    landed
        .slumber
        .as_ref()
        .map_or(1.0, |slumber| slumber_share(slumber, w))
}

/// An own hand card, a Temporary one (R637) at `temporary_discount` off, a Radiant one with
/// `radiant_in_hand` for its Radiant text, and one with two Unit faces with `radiant_face_share` of
/// what the face it will enter with adds to its printed one (`face_uplift`, #1143).
pub(crate) fn hand_card_value(state: &GameState, card: &CardInstance, w: &EvalWeights) -> f64 {
    doomed_hand_card_value(state, card, false, w)
}

/// `hand_card_value`, #1722: while a delayed discard of the hand waits (`doomed`, `discards_hand`), the
/// card keeps the smaller of Temporary's share and `doomed_hand_discount`'s.
fn doomed_hand_card_value(state: &GameState, card: &CardInstance, doomed: bool, w: &EvalWeights) -> f64 {
    let def = find_def(Some(state), &card.def_id);
    let cost = match def {
        None => w.opponent_hand_cost,
        Some(def) => f64::from(query_cost(def)),
    };
    let radiant = match def {
        _ if !card.radiant => 0.0,
        // R423: a Radiant Call to Chaos rolls CALL_TO_CHAOS_RADIANT_EFFECTS where its base face rolls one.
        Some(def) if def.tags.contains(&Tag::CallToChaos) => w.radiant_in_hand.max(
            w.radiant_chaos_effect
                * f64::from(CALL_TO_CHAOS_RADIANT_EFFECTS - 1)
                * w.hand_per_cost
                * cost.min(w.hand_cost_cap),
        ),
        _ => w.radiant_in_hand,
    };
    let shift = if def.is_none() {
        0.0
    } else {
        w.hand_cost_delta * f64::from(cost_shift(state, card))
    };
    // #1143: no reading at a zero share (the frozen baseline's).
    let uplift = match def {
        Some(def) if w.radiant_face_share != 0.0 => w.radiant_face_share * face_uplift(state, card, def, w),
        _ => 0.0,
    };
    // R637: `is_temporary_card` reads the definition, so a card without one is never asked.
    let temporary = if def.is_some() && is_temporary_card(state, card) {
        1.0 - w.temporary_discount
    } else {
        1.0
    };
    // #1722: a hand its owner's delayed discard will empty loses what a Temporary card does, once.
    let kept = if doomed {
        temporary.min(1.0 - w.doomed_hand_discount)
    } else {
        temporary
    };
    // #1886: a card that owes an extra turn once cast (R846), as the build finds it (#3116).
    let turn = if is_extra_turn_card(&card.def_id) {
        w.extra_turn_in_hand * w.extra_turn
    } else {
        0.0
    };
    (w.hand_card + w.hand_per_cost * cost.min(w.hand_cost_cap) + radiant + uplift + turn - shift)
        * brittle_share(card, w)
        * kept
}

/// R4154400, R4812000, §2.3: the crystals a turn adds to a seat's maximum while its crystal count is under its
/// cap (`next_turn_crystals`).
const CRYSTALS_PER_TURN: i32 = 1;

/// R4154400, R4812000, §2.3: the crystals `side`'s next refresh brings, read off the public counts and never
/// through the handicap (R180), as `lost_crystals` reads them: this turn's maximum, `CRYSTALS_PER_TURN` more
/// while its crystal count under the cap is under `MAX_MANA` raised by what effects raised the seat's cap for
/// the rest of the game (`mana_cap_bonus`, FvH #18, R5223000), moved by the next-turn rider (`rider_crystals`).
/// That count is the maximum less what stands on top of the cap (`max_mana_for`): the modifier for the rest
/// of the game (`mana.perm_mod`) and the crystals stolen past the cap (R4331001). Not counted: temporary mana a
/// later play might make, and a maximum §2.3 floors at 0, read as if nothing were floored.
fn next_turn_crystals(side: &PlayerState) -> i32 {
    let max = side.mana.max;
    let capped = max - side.mana.perm_mod - stolen_mana_crystals_of(side);
    let cap = MAX_MANA + side.mana_cap_bonus.unwrap_or(0);
    let grown = if capped < cap {
        max + CRYSTALS_PER_TURN
    } else {
        max
    };
    grown + rider_crystals(side)
}

/// R4154400: whether `card`, in `seat`'s own hand, is a dead Tradable card: Tradable now (`is_tradable`, a
/// lent Tradable included, R1864002) with an own cost (`own_cost`; an X-cost card has none) that neither this
/// turn's crystals nor its next refresh's (`next_turn_crystals`) pay for. A Trade swaps it for a card drawn
/// and puts it back in the deck, under the top (R2657003), so the move order tries that Trade before the
/// plays (`candidates.rs`) and `material` holds it at `dead_tradable_discount` off. R4812000: that refresh
/// grows only while the count under the cap does. R5888008: so is an unfreed `AI_TRADED_UNFREED` card.
pub fn dead_in_hand(state: &GameState, seat: PlayerId, card: &CardInstance) -> bool {
    (own_cost(state, card).is_some_and(|cost| cost > next_turn_crystals(&state.players[seat]))
        || (AI_TRADED_UNFREED.contains(&card.def_id.as_str()) && !crate::candidates::frees_held(state, seat)))
        && is_tradable(state, card)
}

/// An own hand card's place in `material`: `doomed_hand_card_value`, but a dead Tradable card at
/// `dead_tradable_discount` off (`dead_in_hand`, R4154400; no reading at a zero share). R4410001:
/// Stinkyscape #89 Spice is priced as a hand card, the Credits it pays counted once its play or discard
/// gains them; R4440002: at `credits_card_discount` off, as any card that pays Credits as a Resource does
/// (`pays_credits_like_a_resource`), so its play, the sale, reads as a gain more often (no reading at a
/// zero share).
fn own_hand_card_value(
    state: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    doomed: bool,
    w: &EvalWeights,
) -> f64 {
    let value = doomed_hand_card_value(state, card, doomed, w);
    let value = if w.dead_tradable_discount != 0.0 && dead_in_hand(state, seat, card) {
        value * (1.0 - w.dead_tradable_discount)
    } else {
        value
    };
    if w.credits_card_discount != 0.0 && pays_credits_like_a_resource(card) {
        value * (1.0 - w.credits_card_discount)
    } else {
        value
    }
}

/// R3951100: whether a Feng Shui acts on either side of the field (Meditative #40, R984), which
/// `feng_shui_outlook` and the move order (`candidates.rs`) ask before they judge a card.
pub(crate) fn feng_shui_acts(state: &GameState) -> bool {
    PLAYER_IDS
        .into_iter()
        .any(|player| acting_with_flag(state, player, |flags| flags.feng_shui))
}

/// R3951100: how the acting Feng Shuis would judge `seat`'s face-up play of `card` now, by its element
/// against the seat's last (R981–R984): the verdict, every judge's alike, and the hits they would deal
/// the seat's hero for it (R985), or `None` when none judges it. A card without a definition (a
/// placeholder) is judged by none, since its element is unknown.
pub(crate) fn feng_shui_verdict(
    state: &GameState,
    seat: PlayerId,
    card: &CardInstance,
) -> Option<(FengShuiOutcome, i32)> {
    find_def(Some(state), &card.def_id)?;
    let verdicts = subsystems::feng_shui::verdicts(state, seat, card);
    let outcome = verdicts.first()?.outcome;
    Some((outcome, verdicts.iter().map(|verdict| verdict.damage).sum()))
}

/// R3951100: what `seat`'s next face-up play is worth to it while a Feng Shui acts: of the cards in its own
/// hand a Feng Shui would judge, the best verdict its last element gives one (R981). A reward counts what
/// the card would gain in hand as Radiant (`hand_card_value`, R983), a punishment its hits' cost on
/// `hero_value`'s curve, never below 1 life (R985), and a neutral verdict nothing. The best alone, since
/// the seat chooses which card it plays first and only that one is judged by this element, so a hand of
/// rewarded cards is no reason to hold them back. The seat's own hand only: the enemy's is hidden. While a
/// Feng Shui of the seat's own acts, the Auspicious Rock its next turn's Activate adds (`coming_rock`,
/// R4783041) is one more card it may play first, so a hand the element punishes costs nothing while that Rock
/// is not punished, and the Rock's own reward counts.
fn feng_shui_outlook(state: &GameState, seat: PlayerId, w: &EvalWeights) -> f64 {
    if !feng_shui_acts(state) {
        return 0.0;
    }
    let life = effective_life(state, seat);
    let start = starting_life(state, seat);
    let rock = coming_rock(state, seat);
    state.players[seat]
        .hand
        .iter()
        .chain(rock.as_ref())
        .filter(|card| {
            find_def(Some(state), &card.def_id).is_some() && subsystems::feng_shui::judged(state, card)
        })
        .map(|card| match feng_shui_verdict(state, seat, card) {
            Some((FengShuiOutcome::Positive, _)) => {
                let mut radiant = card.clone();
                radiant.radiant = true;
                hand_card_value(state, &radiant, w) - hand_card_value(state, card, w)
            }
            Some((FengShuiOutcome::Negative, damage)) => {
                let taken = damage.min(life - 1).max(0);
                hero_value(life - taken, start, w) - hero_value(life, start, w)
            }
            None => 0.0,
        })
        .reduce(f64::max)
        .unwrap_or(0.0)
}

/// R4783041: the id of the Rock `coming_rock` makes, which no card of a game takes (theirs are `c<n>`).
const COMING_ROCK_ID: &str = "ai-coming-rock";

/// R4783041: the Auspicious Rock (`AI_FENG_SHUI_ROCK`) the Activate of a Feng Shui of `seat`'s own adds to
/// its hand at its next turn (once a turn, free, R384), Radiant when one of its Feng Shuis runs its Radiant
/// face, as a hand card no state holds; `None` while none of its own acts (a face-down one's text sleeps) or
/// the catalog has no Rock. A Feng Shui leaving the field before then is not modelled, as R3951100 has it.
fn coming_rock(state: &GameState, seat: PlayerId) -> Option<CardInstance> {
    if !acting_with_flag(state, seat, |flags| flags.feng_shui) {
        return None;
    }
    find_def(Some(state), AI_FENG_SHUI_ROCK)?;
    let mut rock = new_instance(&mut 0u32, AI_FENG_SHUI_ROCK, seat, Zone::Hand { player: seat });
    rock.id = COMING_ROCK_ID.to_string();
    rock.radiant = state.players[seat]
        .backrow
        .iter()
        .flatten()
        .any(|card| card.radiant && flags_of(state, card).feng_shui == Some(true));
    Some(rock)
}

/// R962: the steps a Jade Counter at `jade` has climbed toward the next threshold it has not crossed.
/// It only rises (R961): toward JADE_BEAUTY_AT, then toward JADE_ASCEND_AT, then none.
fn jade_steps(jade: i32) -> i32 {
    if jade < JADE_BEAUTY_AT {
        jade
    } else if jade < JADE_ASCEND_AT {
        jade - JADE_BEAUTY_AT
    } else {
        0
    }
}

/// R844: the crystals `side` will not get from the refreshes it still has to lose past this turn's
/// (one lost this turn is already in its current mana). Each is priced at `mana.max`, not the coming
/// turn's maximum, which reads the handicap (`max_mana_for`; R180); the first also loses the rider
/// it spends, floored at 0 as a refresh is.
fn lost_crystals(side: &PlayerState) -> i32 {
    let left = lost_refreshes_left(side);
    if left == 0 {
        return 0;
    }
    (side.mana.max + side.mana.next_turn_mod).max(0) + (left - 1) * side.mana.max
}

/// §2.3: the crystals `side`'s next-turn rider moves its coming refresh by, no lower than a refresh
/// of 0, and none while that refresh is lost, which spends it (R844; `lost_crystals` counts it).
fn rider_crystals(side: &PlayerState) -> i32 {
    if lost_refreshes_left(side) > 0 {
        return 0;
    }
    side.mana.next_turn_mod.max(-side.mana.max)
}

/// §9.9, R5122000: the sum of unconditional price hikes on `side`'s cards during its coming turn
/// (e.g. IA #123 Cost Injection, IA #144 Total Compromise, IA #225 Root Kit, C+ T-AI-7 Alignment Tax).
/// Reads each PlayerModifier with kind CostRule having amount > 0, no types, no minCost, no created-only
/// filter, no set_to, and no from_opponents_deck limit, whose NextTurnOf turn has not started yet.
fn coming_cost_hike(state: &GameState, player: PlayerId, side: &PlayerState) -> i32 {
    let mut total = 0;
    for modifier in &side.mods {
        let ModifierExpiry::NextTurnOf {
            player: of,
            from_turn,
        } = modifier.expiry
        else {
            continue;
        };
        if of != player {
            continue;
        }
        // R48, R5122000: NextTurnOf expires at cleanup when turn > from_turn and of == player
        // (modifiers::expire_modifiers). Before player's taxed turn begins (turn <= from_turn
        // or active != player, accounting for extra turns and own-turn self-tax), or at the start
        // of that taxed turn before cards have been played, the hike is pending.
        let turn_not_started =
            state.turn <= from_turn || state.active != player || side.turn_log.cards_played == 0;
        if !turn_not_started {
            continue;
        }
        let ModifierKind::CostRule { rule } = &modifier.kind else {
            continue;
        };
        if rule.types.is_some()
            || rule.min_cost.is_some()
            || rule.created == Some(true)
            || rule.from_opponents_deck == Some(true)
            || rule.set_to.is_some()
        {
            continue;
        }
        let amount = rule.amount.unwrap_or(0);
        if amount > 0 {
            total += amount;
        }
    }
    total
}

/// R5246000, R4590001: the misfires waiting on `side`'s next face-up Spells (IA #130 Prompt Injection): its
/// live `RandomTargetsNextSpell` modifiers, each removed once a Spell spends it.
fn coming_random_targets(state: &GameState, side: &PlayerState) -> i32 {
    side.mods
        .iter()
        .filter(|modifier| {
            matches!(modifier.kind, ModifierKind::RandomTargetsNextSpell) && modifier_is_live(state, modifier)
        })
        .count() as i32
}

/// R5353000, §6.3, R688: the plays `player`'s coming turn loses to Locks on its empty unit zones. Of the zones a
/// play could enter but for a Lock (empty, a GIGA covering none, R3546000; no void or hole, R3554000; unreserved,
/// R64), `open` are unLocked (`is_open`). It expects `min(hand, AI_LOCKED_PLAYS)` plays and loses those beyond
/// `open`. It reads the hand's public count only (R185), and is 0 with no Locked unit zone.
pub fn locked_unit_plays(state: &GameState, player: PlayerId) -> i32 {
    let side = &state.players[player];
    if !side.locks.units.contains(&true) {
        return 0;
    }
    let (mut room, mut open) = (0, 0);
    for slot in slots_of(player, Row::Units) {
        if !takes_move(state, slot) || in_hole(state, slot) {
            continue;
        }
        room += 1;
        if !is_locked(state, slot) {
            open += 1;
        }
    }
    let expected = (side.hand.len() as i32).min(AI_LOCKED_PLAYS);
    (expected.min(room) - open).max(0)
}

/// R844, R5122000, R5353000, §2.3, §9.9: what `side`'s coming refreshes will or will not give: its rider for or
/// against it, the refreshes it still has to lose against it, unconditional price hikes against it and, for the
/// seat's opponent alone before its turn starts, the plays Locks on its empty unit zones cost it
/// (`locked_unit_plays`; the seat's own Locks meet its plays in `legal_actions`, and Showdown's lift at the
/// caster's turn start, R945).
fn coming_refreshes(
    state: &GameState,
    seat: PlayerId,
    player: PlayerId,
    side: &PlayerState,
    w: &EvalWeights,
) -> f64 {
    let lock = if player != seat
        && w.enemy_zone_lock != 0.0
        && (state.active != player || side.turn_log.cards_played == 0)
    {
        w.enemy_zone_lock * w.next_turn_mana * f64::from(locked_unit_plays(state, player))
    } else {
        0.0
    };
    w.next_turn_mana * f64::from(rider_crystals(side))
        - w.lost_refresh * f64::from(lost_crystals(side))
        - w.cost_hike * w.next_turn_mana * f64::from(AI_TAXED_PLAYS * coming_cost_hike(state, player, side))
        - lock
}

/// R844, §2.3: `coming_refreshes` for `seat` less its enemy's, the share of `evaluate` the coming
/// refreshes make up and spend as they run; `reply_score` takes it from the line's end.
pub fn coming_mana(state: &GameState, seat: PlayerId, w: &EvalWeights) -> f64 {
    coming_refreshes(state, seat, seat, &state.players[seat], w)
        - coming_refreshes(state, seat, seat.opponent(), &state.players[seat.opponent()], w)
}

/// R437: the `unit_worth` of the enemy units a delayed effect `player` owns has marked, each once (an entry
/// `redact` dropped, R185, counts nothing). A mark on a hand card (R1141), a backrow card or an own unit counts
/// nothing, nor does an unmarked effect (as often a cost as a payoff; a countdown is weighed in `reply_score`,
/// #1995) or a delayed destroy's mark on a unit Indestructible now, which it spares (Classic #20, R46).
fn marked_enemy_worth(state: &GameState, player: PlayerId, w: &EvalWeights, prices: &Prices) -> f64 {
    let Some(marks) = &state.marks else {
        return 0.0;
    };
    let enemy = active_units_of(state, player.opponent());
    let mut counted: Vec<&str> = Vec::new();
    let mut worth = 0.0;
    for mark in marks {
        let Some(entry) = state
            .delayed
            .iter()
            .find(|entry| entry.id == mark.delayed_id && entry.owner == player)
        else {
            continue;
        };
        if counted.contains(&mark.instance_id.as_str()) {
            continue;
        }
        if let Some(unit) = enemy.iter().find(|unit| unit.id == mark.instance_id) {
            if entry.resume.hook == DELAYED_DESTROY_HOOK && unit_has(state, unit, KeywordKind::Indestructible)
            {
                continue;
            }
            counted.push(mark.instance_id.as_str());
            worth += unit_worth(state, unit, w, prices);
        }
    }
    worth
}

/// B5 E27 (Classic #37 Last Hurrah): whether a delayed discard of `player`'s whole hand waits. The
/// engine runs `DELAYED_DISCARD_HAND_HOOK` as its owner and discards that owner's hand. Every delayed
/// entry `redact` keeps is public (R185).
fn discards_hand(state: &GameState, player: PlayerId) -> bool {
    state
        .delayed
        .iter()
        .any(|entry| entry.owner == player && entry.resume.hook == DELAYED_DISCARD_HAND_HOOK)
}

/// R458: how many rest-of-game start-of-turn effects `side` holds.
fn start_of_turn_effects(side: &PlayerState) -> i32 {
    side.mods
        .iter()
        .filter(|held| matches!(held.kind, ModifierKind::StartOfTurnEffect { .. }))
        .count() as i32
}

/// R848, R849: how far `player` has come toward one held alternative win, in [0, 1]: the measure
/// `condition_met` reads (the hero's health, the graveyard's count, the lesser of the acting Units'
/// two totals, `board_totals`) over the threshold. A threshold of 0 or less is met.
fn alt_win_progress(state: &GameState, player: PlayerId, condition: AltWinCondition, threshold: i32) -> f64 {
    if threshold <= 0 {
        return 1.0;
    }
    let now = match condition {
        AltWinCondition::Health => state.players[player].hero.health,
        AltWinCondition::Graveyard => state.players[player].graveyard.len() as i32,
        AltWinCondition::Board => {
            let (attack, health) = board_totals(state, player);
            attack.min(health)
        }
    };
    (f64::from(now) / f64::from(threshold)).clamp(0.0, 1.0)
}

/// R848, R169: `alt_win` times the square of the progress of `player`'s closest held alternative win.
/// Any one met wins, so the others add nothing. Both seats see each condition and its progress (its
/// badge), so it counts for its holder and against the holder's enemy alike.
fn alt_win_worth(state: &GameState, player: PlayerId, w: &EvalWeights) -> f64 {
    let closest = state.players[player]
        .mods
        .iter()
        .filter_map(|held| match &held.kind {
            ModifierKind::AltWin { condition, threshold } => {
                Some(alt_win_progress(state, player, *condition, *threshold))
            }
            _ => None,
        })
        .fold(0.0, f64::max);
    w.alt_win * closest * closest
}

/// §3.2, R13: what the cards dormant under `player`'s Stack piles are worth. The seat reads its own unit
/// piles card by card, each at `dormant_share` of its `unit_worth`; every other dormant card counts
/// `dormant_card`: the enemy's unit piles, and every backrow pile, whose cards both seats see only as a
/// count (R447; `redact` makes a face-down one a placeholder, R185).
fn dormant_worth(
    state: &GameState,
    player: PlayerId,
    seat: PlayerId,
    w: &EvalWeights,
    prices: &Prices,
) -> f64 {
    let side = &state.players[player];
    let beneath = side.units.iter().flatten().flat_map(|pile| pile.iter().skip(1));
    let buried = side.backrow_piles.iter().flatten().map(Vec::len).sum::<usize>();
    let units = if player != seat {
        beneath.count() as f64 * w.dormant_card
    } else if w.dormant_share != 0.0 {
        beneath
            .map(|card| w.dormant_share * unit_worth(state, card, w, prices))
            .sum::<f64>()
    } else {
        0.0
    };
    units + buried as f64 * w.dormant_card
}

/// R2380000: the share of its awake worth a Dormant card keeps: `slumber_turn_share` for each turn left on
/// its countdown, or `slumber_waiting_share` when it has none and waits for an effect.
fn slumber_share(slumber: &Slumber, w: &EvalWeights) -> f64 {
    match slumber.turns {
        Some(turns) => w.slumber_turn_share.powi(turns.max(0)),
        None => w.slumber_waiting_share,
    }
}

/// R2380000: what a Dormant card on the field (§6.1, R1839000) is worth: the `unit_worth` of the same
/// card awake, `slumber_turn_share` for each turn left on its countdown, or `slumber_waiting_share`
/// when it has none and waits for an effect (no call at a zero share). R3064000: plus `awaken` of what
/// its wake trigger gives (`awaken_price`), inside the same share. Its status and countdown are on both
/// seats' views (R185), so the seat prices its enemy's alike.
fn slumber_worth(
    state: &GameState,
    unit: &CardInstance,
    slumber: &Slumber,
    w: &EvalWeights,
    prices: &Prices,
) -> f64 {
    let share = slumber_share(slumber, w);
    if share == 0.0 {
        return 0.0;
    }
    let mut awake = unit.clone();
    awake.slumber = None;
    // R3575404: the use that wakes it was priced from the sleeping card, so its price already reads the
    // wait; `unit_worth` of the awake copy counts the awake copy's own Activate inside the share, and the
    // rest of the sleeper's is put back: all of it for a Dormant Starship, whose launch the awake copy
    // no longer has (R4799003).
    let waking = if acts_to_awaken(state, unit) {
        let kept = share * activation_price(state, &awake, w, prices);
        brittle_share(unit, w) * w.activation * (activation_price(state, unit, w, prices) - kept)
    } else {
        0.0
    };
    share * (unit_worth(state, &awake, w, prices) + w.awaken * awaken_price(state, unit, w, prices))
        + w.turn_hook * yard_price(state, unit, w, prices)
        + waking
}

/// R3575402: what one turn start's fuse gives a shipyard's controller (`yard_probe`), by `prices`, while
/// it lies Dormant as a Starship (`yard_fires`). It is no hook of its text (`has_turn_hook`), so
/// `turn_hook_price` never counts it while the shipyard holds no granted End of turn, which none can be
/// given (R5436000), and it fuses while the card sleeps, so `slumber_worth` adds it
/// outside the slumber share: the probe's own evaluation already reads the hull at that share. 0 where
/// `prices` has no entry and at a zero `turn_hook` weight.
fn yard_price(state: &GameState, unit: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    if w.turn_hook == 0.0 || !yard_fires(state, unit) || has_turn_hook(state, unit) {
        return 0.0;
    }
    priced_entry(state, &prices.turn_hooks, unit).map_or(0.0, |entry| entry.price)
}

/// R3822000: the life `player`'s hero will lose to its Burn and Toxic over their next `AI_AFFLICTION_TICKS`
/// turn starts, each tick a hit as `projected_hero_damage` reads it (Burn's through Armor, Toxic's
/// piercing it, R3540001; the divisors and caps for both), at most all but 1 of its life: the reply
/// already plays out a tick that kills. 0 at a zero `hero_affliction`, with neither counter, or at 1 life.
/// With `w.pool_and_conversion_read`, the side's damage pools soak what they can of each tick's hits,
/// refilled at the turn start before it (R4064000).
fn coming_hero_ticks(state: &GameState, player: PlayerId, w: &EvalWeights) -> i32 {
    hero_ticks(
        state,
        player,
        hero_burn_of(state, player),
        hero_toxic_of(state, player),
        w,
    )
}

/// `coming_hero_ticks` with `burn` and `toxic` on `player`'s hero in place of the counters it has.
fn hero_ticks(state: &GameState, player: PlayerId, burn: i32, toxic: i32, w: &EvalWeights) -> i32 {
    let life = effective_life(state, player);
    if w.hero_affliction == 0.0 || (burn == 0 && toxic == 0) || life <= 1 {
        return 0;
    }
    let pool = refilled_pool(state, player, w);
    let mut taken: i32 = 0;
    for tick in 1..=AI_AFFLICTION_TICKS {
        let burning = burning_at(burn, tick);
        let mut left = pool;
        if burning > 0 {
            let hit = subsystems::projected_hero_damage(state, player, burning, false);
            taken = taken.saturating_add(soaked(&mut left, hit));
        }
        if toxic > 0 {
            let hit = subsystems::projected_hero_damage(state, player, toxic, true);
            taken = taken.saturating_add(soaked(&mut left, hit));
        }
    }
    taken.min(life - 1)
}

/// R5229000: the life `more_burn` more Burn and `more_toxic` more Toxic on `player`'s hero take over the
/// coming ticks (`coming_hero_ticks`), past what its counters take already: what a hit's riders cost a
/// hero it leaves standing (§4.4 step 7).
pub(crate) fn hero_ticks_added_by(
    state: &GameState,
    player: PlayerId,
    more_burn: i32,
    more_toxic: i32,
    w: &EvalWeights,
) -> i32 {
    let (burn, toxic) = (hero_burn_of(state, player), hero_toxic_of(state, player));
    hero_ticks(
        state,
        player,
        burn.saturating_add(more_burn),
        toxic.saturating_add(more_toxic),
        w,
    ) - hero_ticks(state, player, burn, toxic, w)
}

/// R4064001: the life `amount` more of `kind` on `player`'s hero takes over the coming ticks
/// (`coming_hero_ticks`), past what its counters take already: what a hit that Burns or is Toxic instead
/// costs a hero.
pub(crate) fn hero_ticks_added(
    state: &GameState,
    player: PlayerId,
    kind: Affliction,
    amount: i32,
    w: &EvalWeights,
) -> i32 {
    match kind {
        Affliction::Burn => hero_ticks_added_by(state, player, amount, 0, w),
        Affliction::Toxic => hero_ticks_added_by(state, player, 0, amount, w),
    }
}

/// R4064000: what `player`'s damage pools soak of one turn start's ticks, refilled first (the refill,
/// `turns_started`, comes before the tick, R3540001); 0 without `w.pool_and_conversion_read`.
fn refilled_pool(state: &GameState, player: PlayerId, w: &EvalWeights) -> i32 {
    if w.pool_and_conversion_read {
        damage_pool_of(state, player, true)
    } else {
        0
    }
}

/// R4064000: what is left of `hit` once damage pools with `left` to soak take what they can, taken off
/// `left` (§4.4 step 3b).
fn soaked(left: &mut i32, hit: i32) -> i32 {
    let take = hit.min(*left).max(0);
    *left -= take;
    hit - take
}

/// §4.4 steps 2 to 3b for `by`'s strike of `hit` on `me`: less `armor` unless it pierces (R346), within
/// `me`'s own cap (R2179005), less what `pool` soaks of it (R4064000).
fn struck(
    state: &GameState,
    me: &CardInstance,
    armor: i32,
    by: &CardInstance,
    hit: i32,
    mut pool: i32,
) -> i32 {
    let dealt = if pierces(state, Some(by), None) {
        hit
    } else {
        (hit - armor).max(0)
    };
    soaked(
        &mut pool,
        unit_damage_cap(state, me).map_or(dealt, |cap| dealt.min(cap)),
    )
}

/// A hero's side of the ledger: its concave life (`effective_life`, R964000) and its armor, less
/// `hero_affliction` of what `ticks` (`coming_hero_ticks`) costs on that curve (R3822000).
fn hero_side(state: &GameState, player: PlayerId, ticks: i32, w: &EvalWeights) -> f64 {
    let life = effective_life(state, player);
    let start = starting_life(state, player);
    let side = hero_value(life, start, w) + w.hero_armor * f64::from(hero_armor_of(state, player));
    if ticks == 0 {
        return side;
    }
    side - w.hero_affliction * (hero_value(life, start, w) - hero_value(life - ticks, start, w))
}

/// R5455000: what the marks written on `side`'s library cards since they went in would add to those cards in
/// hand: for each card that differs from its `knownAs` record (R311) by a Radiant face the record does not
/// show or a nonzero `costMod`, `hand_card_value` of the card less `hand_card_value` of the same card with
/// the record's face and no `costMod`. A card that matches its record costs two comparisons and no
/// `hand_card_value` call. A card with no record is never read: one never shown to its owner (R312), or a
/// placeholder, since `to_placeholder` clears the record. The card keeps its own definition, so only the
/// two marks the hand prices count, never a change of the card itself. At a decision's root the
/// seat's library holds no such card, since `redact` rebuilds each from its record (R2691000); only a
/// searched line's own plays write one.
fn library_marks_worth(state: &GameState, side: &PlayerState, w: &EvalWeights) -> f64 {
    let mut worth = 0.0;
    for card in &side.library {
        let Some(known) = &card.known_as else {
            continue;
        };
        if card.radiant == known.radiant && card.cost_mod == 0 {
            continue;
        }
        let mut recorded = card.clone();
        recorded.radiant = known.radiant;
        recorded.cost_mod = 0;
        worth += hand_card_value(state, card, w) - hand_card_value(state, &recorded, w);
    }
    worth
}

/// Everything on one side but the hero: the board and the cards dormant under its piles, what it has
/// banked, what its coming refreshes will or will not give, the misfires waiting on its next Spells
/// (R5246000), the backrow (an enemy face-down card by the cost it shows, never a Unit standing there,
/// R2490000), the infinite mana a card on its field will give it (R5413000), the hand (an enemy's by its
/// size, less the Nerfs written on it, R5246000), the cards in its graveyard it may still play from there
/// (#2928), the library by its size and, for the seat's own, the marks a line wrote on it (R5455000), and
/// the fatigue draws it has taken.
fn material(state: &GameState, player: PlayerId, seat: PlayerId, w: &EvalWeights, prices: &Prices) -> f64 {
    let side = &state.players[player];
    let mut value = 0.0;
    for unit in units_on_field_of(state, player) {
        value += match &unit.slumber {
            None => unit_worth(state, unit, w, prices),
            Some(slumber) => slumber_worth(state, unit, slumber, w, prices),
        };
    }
    value += dormant_worth(state, player, seat, w, prices);

    // R1224: a debt is coming turns' mana spent early, so it counts against the side that owes it.
    value -= w.owed_mana * f64::from(owed_mana_of(state, player));
    value += coming_refreshes(state, seat, player, side, w);
    // R5246000: each misfire waiting on the side's next Spell against it, outside `coming_refreshes`, so a
    // reply that spends one keeps no credit for it (`replied_score`): its play already drew the random
    // targets. No reading at a zero share (the frozen baseline's).
    if w.random_targets != 0.0 {
        value -= w.random_targets * f64::from(coming_random_targets(state, side));
    }
    // #1086: what the side has banked in state both seats see (R185): Jade steps (R962), extra
    // turns (R846) and the enemy units it has marked (R437; no `unit_worth` call at a zero share).
    value += w.jade_step * f64::from(jade_steps(side.jade.unwrap_or(0)));
    value += w.extra_turn * f64::from(side.extra_turns.unwrap_or(0));
    // R1855003, #1886: the misses the side's Scanning Probes have banked. Own side only: a miss is
    // silent, so the enemy's count is no fact the seat has.
    if player == seat {
        value += w.anomaly_miss * f64::from(side.anomaly_misses.unwrap_or(0));
        // #2389: the Credits the side holds, at what they buy at the Marketplace (R1853002), so a
        // Resource's quote (R2250001) and a buy's price count. Own side only, as the anomaly misses.
        value += w.market_credit * f64::from(side.market_credits.unwrap_or(0));
    }
    if w.marked_share != 0.0 {
        value += w.marked_share * marked_enemy_worth(state, player, w, prices);
    }
    // #1722: what the side holds in its player modifiers, both seats' (R169): its rest-of-game
    // start-of-turn effects (R458) and its closest alternative win (R848).
    value += w.start_of_turn_effect * f64::from(start_of_turn_effects(side));
    value += alt_win_worth(state, player, w);
    // R1225: on its controller's turn, an unused base-face Jlarna is tributed at end of turn, so it
    // is worth nothing.
    let lapsing: Vec<String> = if state.active == player {
        credit_lapsing(state, player)
    } else {
        Vec::new()
    };

    for card in side.backrow.iter().flatten() {
        // R2490000: a Unit standing in the backrow is priced once, as the Unit the unit walk above
        // priced, never again as a backrow card (R1081000: it is a Unit for every rule, and a count
        // of permanents counts it once).
        if w.standing_unit_priced_once && is_standing_unit(state, card) {
            continue;
        }
        if lapsing.iter().any(|id| id == &card.id) {
            continue;
        }
        let def = find_def(Some(state), &card.def_id);
        match def {
            Some(def) if readable_by(state, card, seat) => {
                // R4154402: a card a Living Bomb destroys at its controller's next turn start keeps Brittle
                // 1's share, the smaller of that and its own Brittle share counting.
                let kept = brittle_share(card, w).min(plague_share(state, card, w));
                value += kept * (w.backrow_base + w.backrow_per_cost * f64::from(query_cost(def)));
                // R2477000, R2565000: what one firing of its turn hooks gives its controller, as the root
                // priced it; either side's, since a card the seat can read is one it may price.
                value += w.turn_hook * turn_hook_price(state, card, w, prices);
                // R2687000: what its Death leaves its controller, as the root priced it, outside its
                // Brittle share as a unit's is (R2424000): a crumble is a destroy, so a card that crumbles
                // still pays it. Either side's; an enemy face-down card is not here.
                value += w.death * death_price(state, card, w, prices);
                // R2603000: what one use of its Activate gives its controller, as the root priced it, inside
                // its Brittle share as a unit's is (R2564000); either side's.
                value += kept * w.activation * activation_price(state, card, w, prices);
                // B3.1: a Unit in waiting (`unit_worth` brings its own Brittle share), with stats (R2280000).
                if w.animated_share != 0.0 && animated_with_stats(state, card).is_some() {
                    value += w.animated_share * unit_worth(state, card, w, prices);
                }
                // §10.1, R27/R62: a grade counter's banked steps are worth their own. On the controller's
                // own turn a rise this turn's plays already arm counts as banked (`grade_rises`), so the
                // beam can prefer the lines that set it off.
                if card.counters.grade.is_some() {
                    let grade = subsystems::grade_of(card);
                    if !subsystems::is_terminal_grade(grade) {
                        let armed = card.controller == state.active && subsystems::grade_rises(state, card);
                        value += w.grade_counter * f64::from(grade - FIRST_GRADE + i32::from(armed));
                    }
                }
            }
            // A card the seat cannot read counts alike whatever cost it shows (R4702003).
            _ => value += w.enemy_face_down,
        }
    }
    // R5413000: the infinite mana a card on the side's field will give it. No reading at a zero share (the
    // frozen baseline's).
    if w.infinite_mana != 0.0 {
        value += w.infinite_mana * infinite_mana_worth(state, player, seat, w, prices);
    }

    let doomed = discards_hand(state, player);
    if player == seat {
        for card in &side.hand {
            value += own_hand_card_value(state, seat, card, doomed, w);
        }
        // R3951100: the verdict the seat's next face-up play would get (no reading at a zero share).
        if w.feng_shui_outlook != 0.0 {
            value += w.feng_shui_outlook * feng_shui_outlook(state, seat, w);
        }
    } else {
        let mut unseen = side.hand.len() as f64 * (w.hand_card + w.hand_per_cost * w.opponent_hand_cost);
        // R5246000: each open Nerf on an enemy hand card (`hand_nerfs`) against it, in the hand's doomed share
        // as the cards are; `redact` drops a hidden card's, so only a line's own and a readable card's count
        // (R185). No reading at a zero share (the frozen baseline's).
        if w.enemy_hand_nerf != 0.0 {
            let nerfs: i32 = side.hand.iter().map(|card| hand_nerfs(state, card)).sum();
            unseen -= w.enemy_hand_nerf * f64::from(nerfs);
        }
        value += if doomed {
            (1.0 - w.doomed_hand_discount) * unseen
        } else {
            unseen
        };
    }
    // #2928, R454, R65: a card in this graveyard its owner may still play from there is one more play
    // the side has, at `graveyard_playable` of its hand price. A graveyard is public (R185), so the
    // enemy's counts card by card too, the same in every world a determinization samples. No call at
    // a zero share (the frozen baseline's).
    if w.graveyard_playable != 0.0 {
        for card in &side.graveyard {
            if playable_from_graveyard(state, card) {
                value += w.graveyard_playable * hand_card_value(state, card, w);
            }
        }
    }
    // R5455000: the marks a line wrote on the seat's own library, never the hidden enemy library's; no
    // reading at a zero share (the frozen baseline's).
    if player == seat && w.library_marks != 0.0 {
        value += w.library_marks * library_marks_worth(state, side, w);
    }

    value + w.library_card * (side.library.len() as f64).min(w.library_comfort)
}

/// R5413000: the crystals an infinite-mana card frees `player`: its hand's cost above its maximum mana, at
/// least `AI_INFINITE_MANA_MIN_FREED` (an empty hand still draws). The seat's own hand is read card by card
/// (`own_cost`; an X-cost card counts 0, an infinite-mana card none, since it is what frees them), an enemy's
/// by its size at `opponent_hand_cost`, never its hidden cards (R185).
pub fn infinite_mana_freed(state: &GameState, player: PlayerId, seat: PlayerId, w: &EvalWeights) -> f64 {
    let side = &state.players[player];
    let cost = if player == seat {
        side.hand
            .iter()
            .filter(|card| flags_of(state, card).infinite_mana != Some(true))
            .map(|card| f64::from(own_cost(state, card).unwrap_or(0).max(0)))
            .sum::<f64>()
    } else {
        side.hand.len() as f64 * w.opponent_hand_cost
    };
    (cost - f64::from(side.mana.max)).max(AI_INFINITE_MANA_MIN_FREED)
}

/// R5413000: what the infinite mana the cards on `player`'s field will give it is worth, before its weight:
/// the crystals it frees (the decision's root reading in `prices`, else `infinite_mana_freed` of `state`) at
/// `next_turn_mana` each, times the nearness of each card whose flags hold `infinite_mana` (`flags_of`, so a
/// fused card's count) among the side's units and the backrow cards the seat can read: 1 awake,
/// `slumber_turn_share` to the power of the Dormant turns it has left, `slumber_waiting_share` with no
/// countdown (R2380000's shares). A face-down card's text sleeps (R1487000).
fn infinite_mana_worth(
    state: &GameState,
    player: PlayerId,
    seat: PlayerId,
    w: &EvalWeights,
    prices: &Prices,
) -> f64 {
    let backrow = state.players[player]
        .backrow
        .iter()
        .flatten()
        .filter(|card| !is_standing_unit(state, card) && readable_by(state, card, seat));
    let mut nearness = 0.0;
    for card in units_on_field_of(state, player).into_iter().chain(backrow) {
        if flags_of(state, card).infinite_mana != Some(true) || lasting_text_dormant(state, card) {
            continue;
        }
        nearness += match card.slumber {
            None => 1.0,
            Some(Slumber { turns: Some(turns) }) => w.slumber_turn_share.powi(turns.max(0)),
            Some(Slumber { turns: None }) => w.slumber_waiting_share,
        };
    }
    if nearness == 0.0 {
        return 0.0;
    }
    let freed = prices
        .infinite_freed_of(player)
        .unwrap_or_else(|| infinite_mana_freed(state, player, seat, w));
    w.next_turn_mana * freed * nearness
}

/// The face damage `attacker`'s board could deal the other hero next turn, as AI_EVAL reads it
/// (`face_threat_with`).
pub fn face_threat(state: &GameState, attacker: PlayerId) -> i32 {
    face_threat_with(state, attacker, &AI_EVAL)
}

/// The face damage `attacker`'s board could deal the other hero next turn: units with attack > 0 that may swing
/// (`can_swing`; with `w.deft_defense_attacks` a Deft unit in Defense Position too, R49), ascending by attack.
/// Taunts soak the attackers they bind (`damage_past_taunts_with`, in the opponent's better order with
/// `w.best_attack_order_past_taunts`, R3937000; a third with `w.giga_cleave_read`, R4257000); each remaining
/// attack goes through `subsystems::projected_hero_damage` (`projected_hero_damage_worn` with
/// `w.armor_wear_read`) (armor, which a Pierce hit skips, R346, and the Anti-oneshot cap), summed.
/// With `w.gauntlet_bars_face_attacks`, an attack `attack_restriction` bars from the hero (a Unit inside The
/// Gauntlet, R1849005) lands nothing past the Taunts. With `w.brittle_crumbles_before_swing`, a unit its own
/// Brittle tick destroys first counts none (`crumbles_before_swing`, R3793000), read as at the end of the turn
/// under way: the player on turn has made this turn's attacks. With `w.affliction_kills_before_swing`, nor does
/// a unit the first tick of its own Burn and Toxic destroys first (`afflicted_before_swing`, R4065000), read the
/// same way. With `w.static_attack_flags_read`, a unit that can only attack the Unit across lands nothing on a
/// hero (R3550001), and one that Ignores Taunt is bound by no Taunt (R3560007). With
/// `w.pool_and_conversion_read`, each hit meets §4.4 steps 3a and 3b as the walk's doc says, each side's pools
/// read as they will stand when the attacks come (R4064000, R4064001). With `w.strike_back_survival_read`
/// (R4402000), an attacker a Taunt's strike back destroys swings no more, and a Frenzy one that destroys the
/// Taunt it attacked and survives has its swings back to `attacks_per_turn`; an exile and a Cleave splash's
/// kill free none. With `w.splash_trample_read` (R4805000), a Cleave splash lands on every unit it strikes,
/// and a Trample attacker's tramples over each onto the hero. With `w.armor_wear_read` (R5228000), each hit on
/// the hero, a Trample excess included, meets the hero's Armor less the points the walk's earlier hits wore off
/// it (R5183000). With `w.kept_sick_read`, a unit its own text keeps summoning sick counts no attack without Rush
/// or Charge and lands none on a hero without Charge (`kept_sick_bars`, R5745000).
pub fn face_threat_with(state: &GameState, attacker: PlayerId, w: &EvalWeights) -> i32 {
    face_threat_from(state, attacker, w, false)
}

/// `face_threat_with`, `on_turn_swings` saying whether the player on turn still has this turn's attacks to
/// come (R3793000). `evaluate_priced` reads it off its `NextSwing`. With `w.frozen_sick_before_swing` and those
/// attacks this turn's, the engine's refusals of this turn apply (R4170000): a Frozen unit counts no attack, one
/// summoning sick without Rush or Charge none, and one with Rush but no Charge none on a hero. `face_threat_with`
/// reads the end of the turn under way, so the flag never acts there.
fn face_threat_from(state: &GameState, attacker: PlayerId, w: &EvalWeights, on_turn_swings: bool) -> i32 {
    let mut attacks: Vec<(&CardInstance, i32, bool)> = Vec::new();
    // R1849005, #3287: while The Gauntlet acts, `attack_restriction` bars a Unit in its lanes from the hero.
    // The board is asked once; a unit's restriction only then, so a board with no Gauntlet reads as before
    // (`active_units_of` and `can_swing` already drop the other refusals, Dormant and "can't attack").
    let gauntlet = w.gauntlet_bars_face_attacks && gauntlet_acts(state);
    let hero = AttackTarget::Hero {
        player: attacker.opponent(),
    };
    // R4064000: the attacks are this turn's only when the player on turn still has them to come.
    let swings_now = state.active == attacker && on_turn_swings;
    // R4170000: and then the engine's refusals of this turn apply to them.
    let refused_now = w.frozen_sick_before_swing && swings_now;
    for unit in active_units_of(state, attacker) {
        let view = unit_view(state, unit);
        let ready = view.position == Position::Atk || (w.deft_defense_attacks && deft_in_defense(&view));
        if view.attack <= 0 || !ready {
            continue;
        }
        if !can_swing(state, unit, &view, w) {
            continue;
        }
        // R3793000, #3793: a unit its own Brittle tick destroys before it can swing deals nothing.
        if w.brittle_crumbles_before_swing && crumbles_before_swing(state, unit, &view, on_turn_swings) {
            continue;
        }
        // R4065000, #4065: nor does one the first tick of its own Burn and Toxic destroys first.
        if w.affliction_kills_before_swing
            && afflicted_before_swing(state, unit, &view, on_turn_swings, true, w)
        {
            continue;
        }
        // R4170000, #4170: this turn a Frozen unit declares no attack, whatever cleanup thaws it, and nor does
        // one that entered the field this turn without Rush or Charge (§4.2 step 1). With Rush and no Charge it
        // may attack only Units (§6.1): a Taunt binds it, but it lands nothing on the hero.
        if refused_now && (unit.frozen.is_some() || is_asleep(state, unit, &view.keywords)) {
            continue;
        }
        let sick_off_hero =
            refused_now && is_sick(state, unit) && !has_keyword(&view.keywords, KeywordKind::Charge);
        let kept_sick_off_hero = kept_sick_bars(state, unit, &view, w, true);
        // R636: the unit's next turn starts with its exertion reset, so a Windfury unit swings twice.
        // Read at the end of the turn under way, nor is it summoning sick then but by its own text
        // (R5745000), so only that and a restriction (`may_hit_hero`) keep a swing off the hero; a side that
        // swings this turn met its sickness above.
        // R3550001, #3909: a unit that can only attack the Unit across never hits a hero. Its flag is read
        // first, so a board with no such unit asks `attack_restriction` nothing more than before.
        let across_only =
            w.static_attack_flags_read && flags_of(state, unit).attacks_only_across == Some(true);
        let may_hit_hero = !sick_off_hero
            && !kept_sick_off_hero
            && (!(gauntlet || across_only) || attack_restriction(state, unit, &hero).is_ok());
        for _ in 0..attacks_per_turn(state, unit) {
            attacks.push((unit, view.attack, may_hit_hero));
        }
    }
    damage_past_taunts_from(state, attacker.opponent(), &attacks, w, swings_now)
}

/// §4.5 step 4: a Reborn unit comes back at 1 health.
const REBORN_HEALTH: i32 = 1;

/// One Taunt's standing while `damage_past_taunts` walks it: the unit, its view, and the shield
/// and health its attackers (and their splashes) have left it with.
#[derive(Clone)]
struct TauntStand {
    unit: CardInstance,
    view: UnitView,
    shield: bool,
    health: i32,
}

impl TauntStand {
    fn of(unit: CardInstance, view: UnitView) -> Self {
        let shield = has_keyword(&view.keywords, KeywordKind::DivineShield);
        let health = view.health;
        Self {
            unit,
            view,
            shield,
            health,
        }
    }
}

/// R4402000: one attacker's standing while `soak_past_taunts` walks it: the Divine Shield and health the
/// Taunts' strikes back have left it, and whether one has destroyed it.
struct AttackerStand {
    shield: bool,
    health: i32,
    destroyed: bool,
}

impl AttackerStand {
    fn of(state: &GameState, attacker: &CardInstance) -> Self {
        let view = unit_view(state, attacker);
        Self {
            shield: has_keyword(&view.keywords, KeywordKind::DivineShield),
            health: view.health,
            destroyed: false,
        }
    }
}

/// `damage_past_taunts_with` at `AI_EVAL`'s weights: what `ready_gap` reads.
pub fn damage_past_taunts(
    state: &GameState,
    defender: PlayerId,
    attacks: &[(&CardInstance, i32, bool)],
) -> i32 {
    damage_past_taunts_with(state, defender, attacks, &AI_EVAL)
}

/// What `attacks` (attacker, its attack, whether it may hit the hero once no Taunt walls it) deal
/// `defender`'s hero once its Taunts have soaked the attackers they bind (those that may not hit the hero
/// first, then the smallest). §4.2 step 3: a Taunt binds only attackers `attack_restriction` lets attack
/// it (R783002, R783003). Each bound attacker is one §4.4 hit on it (#898, R346, R63), capped after Armor by
/// the Taunt's own guard (R2179005), a destroyed Reborn Taunt returning; lane strike (R94) and combat-only
/// bonuses (R1120) stay out. A hit that may not hit the hero (R1849005, #1823) lands nothing past the Taunts.
/// With `w.static_attack_flags_read`, an attacker that Ignores Taunt (R3560007) is bound by none, Defense
/// Position's included. With `w.best_attack_order_past_taunts` (R3937000) the walk runs as the flag's doc
/// says, the larger of its two orders counting. With `w.giga_cleave_read` (R4257000) its Cleave splash is the
/// engine's (`cleaved_neighbours_with`), and a third order, as the flag's doc says, counts when it is larger.
/// With `w.pool_and_conversion_read`, a hit that Burns or is
/// Toxic instead deals nothing (§4.4 step 3a, R4064001), and the defender's damage pools soak what they
/// have left, once across the walk's hits in the order it counts them (step 3b, R4064000); the attacks
/// are this turn's, so each side's pools are read as they stand now. With `w.exile_on_damage_read`
/// (R4065001), a hit or a Cleave splash from an attacker that exiles what it damages removes the Taunt it
/// damages, with no Reborn body back, and a First Strike Taunt that does stops an attacker it damages whole.
/// With `w.strike_back_survival_read` (R4402000), each hit takes the Taunt's strike back (§4.3,
/// `strike_back_spares`): an attacker it destroys swings no more, and a Frenzy one that destroys the Taunt
/// it attacked and survives has its swings back to `attacks_per_turn` (R3543003); an exile and a Cleave
/// splash's kill free none. With `w.splash_trample_read` (R4805000), a Cleave splash also meets each unit
/// that binds nothing more (one without Taunt, a Taunt the walk has passed) as the walk left it, spending
/// the pools, and a Trample attacker's sends what it deals beyond that unit's health to the hero (§4.4
/// step 9). With `w.armor_wear_read` (R5228000), each hit on the hero, a Trample excess included, meets the
/// hero's Armor less the points the walk's earlier hits wore off it (R5183000). With `w.damage_rider_read`
/// too (R5229000), each hit on the hero that leaves it life adds its source's Burn rider (§4.4 step 7,
/// `riders_of`), and that Burn counts as one more unpierced hit after the attacks, the tick at the turn's
/// end (R4154000), through what the pools and the worn Armor have left; a Toxic rider ticks at the hero's
/// own turn start (R3540001) and counts nothing here.
pub fn damage_past_taunts_with(
    state: &GameState,
    defender: PlayerId,
    attacks: &[(&CardInstance, i32, bool)],
    w: &EvalWeights,
) -> i32 {
    damage_past_taunts_from(state, defender, attacks, w, true)
}

/// `damage_past_taunts_with`, `swings_now` saying whether the attacks are this turn's: when not, each side
/// whose turn starts before they land meets them with its damage pools refilled (R4064000, `WalkPools`).
fn damage_past_taunts_from(
    state: &GameState,
    defender: PlayerId,
    attacks: &[(&CardInstance, i32, bool)],
    w: &EvalWeights,
    swings_now: bool,
) -> i32 {
    let pools = WalkPools::of(state, defender, swings_now, w);
    let (mut best, breaker_behind, cleave_behind) =
        soak_past_taunts(state, defender, attacks, w, WalkOrder::Ascending, pools);
    if breaker_behind {
        best = best.max(soak_past_taunts(state, defender, attacks, w, WalkOrder::BreakerFirst, pools).0);
    }
    // R4257000: with `w.giga_cleave_read` only, so `cleave_behind` is false without it.
    if cleave_behind {
        best = best.max(soak_past_taunts(state, defender, attacks, w, WalkOrder::CleaveFirst, pools).0);
    }
    best
}

/// R4064000: the damage pools (§4.4 step 3b) a walk of `defender`'s Taunts meets, and whether it reads
/// them and the conversions (step 3a, R4064001) at all (`w.pool_and_conversion_read`).
#[derive(Clone, Copy)]
struct WalkPools {
    read: bool,
    /// What the defender's pools soak between its Taunts and its hero.
    defender: i32,
    /// What the attacker's pools soak of one First Strike Taunt's strike back.
    attacker: i32,
}

impl WalkPools {
    /// `swings_now`: the attacks are this turn's. A side's pools refill first when its turn starts
    /// before the swings: the attacker's always, the defender's when the attacker is on turn with this
    /// turn's attacks made.
    fn of(state: &GameState, defender: PlayerId, swings_now: bool, w: &EvalWeights) -> Self {
        if !w.pool_and_conversion_read {
            return Self {
                read: false,
                defender: 0,
                attacker: 0,
            };
        }
        let attacker = defender.opponent();
        Self {
            read: true,
            defender: damage_pool_of(state, defender, state.active == attacker && !swings_now),
            attacker: damage_pool_of(state, attacker, !swings_now),
        }
    }

    /// R4064001: whether `source`'s hits Burn or are Toxic instead of dealing damage, as the walk reads it.
    fn converts(&self, state: &GameState, source: &CardInstance) -> bool {
        self.read && converts_to(state, source).is_some()
    }
}

/// R5228000: the hero a walk's hits land on, and the points of its own Armor they have worn off (R5183000).
struct HeroHits {
    hero: PlayerId,
    wear: bool,
    worn: i32,
}

impl HeroHits {
    fn new(hero: PlayerId, w: &EvalWeights) -> Self {
        Self {
            hero,
            wear: w.armor_wear_read,
            worn: 0,
        }
    }

    /// What a hit of `amount` deals the hero (§4.4 steps 2 and 3): through the Armor the walk's earlier hits
    /// left with `armor_wear_read`, through the whole Armor without it.
    fn hit(&mut self, state: &GameState, amount: i32, pierce: bool) -> i32 {
        if self.wear {
            subsystems::projected_hero_damage_worn(state, self.hero, amount, pierce, &mut self.worn)
        } else {
            subsystems::projected_hero_damage(state, self.hero, amount, pierce)
        }
    }
}

/// The order `soak_past_taunts` sends each Taunt's bound attackers in (R3937000, R4257000).
#[derive(Clone, Copy, PartialEq, Eq)]
enum WalkOrder {
    /// The attackers that may not hit the hero first, then the rest, each ascending by attack.
    Ascending,
    /// The same, the first that destroys the Taunt alone going in first (R3937000).
    BreakerFirst,
    /// The same, the first Cleave attacker that destroys it alone and splashes a later Taunt through a GIGA
    /// going in first (R4257000).
    CleaveFirst,
}

/// `damage_past_taunts_with`'s walk in `order` (R3937000, R4257000), whether a Taunt had a lone breaker
/// behind a smaller attacker, and whether one had a lone Cleave breaker whose splash meets a later Taunt
/// through a GIGA behind another attacker (`first_giga_splash_breaker`): the cases where the orders can
/// differ.
fn soak_past_taunts(
    state: &GameState,
    defender: PlayerId,
    attacks: &[(&CardInstance, i32, bool)],
    w: &EvalWeights,
    order: WalkOrder,
    pools: WalkPools,
) -> (i32, bool, bool) {
    let mut breaker_behind = false;
    let mut cleave_behind = false;
    let mut free: Vec<(&CardInstance, i32, bool)> = attacks.to_vec();
    free.sort_by_key(|(_, attack, may_hit_hero)| (*may_hit_hero, *attack));
    let mut stands: Vec<TauntStand> = active_units_of(state, defender)
        .into_iter()
        .map(|unit| TauntStand::of(unit.clone(), unit_view(state, unit)))
        .filter(|stand| has_keyword(&stand.view.keywords, KeywordKind::Taunt))
        .collect();
    stands.sort_by_key(|stand| stand.view.health + stand.view.armor);

    let mut total = 0;
    // R4064000: what the defender's pools have left as the walk's hits land, in the order it counts them.
    let mut pool = pools.defender;
    // R5228000: the Armor the walk's hits have worn off the hero, in the order it counts them.
    let mut hero = HeroHits::new(defender, w);
    // R4402000: each attacker's standing once a Taunt's strike back meets it, with `w`'s flag only.
    let mut standing: IndexMap<&str, AttackerStand> = IndexMap::new();
    // R4805000: the units a splash meets that bind nothing more (no Taunt, a Taunt the walk has passed, a
    // later one a splash destroyed), by id, as the walk has left them: `None` once destroyed with no body back.
    let mut bystanders: IndexMap<String, Option<TauntStand>> = IndexMap::new();
    let mut i = 0;
    while i < stands.len() {
        // R4402000, R636: an attacker a strike back destroyed makes none of its later swings.
        free.retain(|(attacker, _, _)| !struck_down(&standing, attacker));
        let target = AttackTarget::Unit {
            instance: stands[i].unit.clone(),
        };
        // R3560007, #3909: an attacker that Ignores Taunt is bound by no Taunt (§4.2 step 3 skips it).
        let (mut bound, mut unbound): (Vec<_>, Vec<_>) = free.into_iter().partition(|(attacker, _, _)| {
            !(w.static_attack_flags_read && flags_of(state, attacker).ignores_taunt == Some(true))
                && attack_restriction(state, attacker, &target).is_ok()
        });
        // R3937000: the smallest attacker that destroys this Taunt alone, when a smaller one comes first.
        if w.best_attack_order_past_taunts
            && let Some(at) = bound.iter().position(|(attacker, attack, _)| {
                breaks_alone(state, attacker, *attack, &stands[i], pool, &pools, w)
            })
            && at > 0
        {
            if order == WalkOrder::BreakerFirst {
                bound[..=at].rotate_right(1);
            } else {
                breaker_behind = true;
            }
        }
        // R4257000: the first Cleave attacker that destroys this Taunt alone and splashes a later one through
        // a GIGA. A wall with no GIGA left to walk asks nothing more than before.
        if w.giga_cleave_read
            && stands[i..].iter().any(|stand| is_giga(&stand.unit))
            && let Some(at) =
                first_giga_splash_breaker(state, &bound, &stands[i], &stands[i + 1..], pool, &pools, w)
            && at > 0
        {
            if order == WalkOrder::CleaveFirst {
                bound[..=at].rotate_right(1);
            } else {
                cleave_behind = true;
            }
        }
        let mut bound = bound.into_iter();
        // R3937000: the attackers this Taunt stops whole, waiting until it is destroyed.
        let mut stopped: Vec<(&CardInstance, i32, bool)> = Vec::new();
        let mut poisoned = false;
        // R4065001: an exiling hit removes the Taunt whole: no Reborn body comes back.
        let mut exiled = false;
        // R4402000, R3543003: the Frenzy attacker whose hit destroyed this Taunt and that survived it.
        let mut frenzied: Option<(&CardInstance, i32, bool)> = None;
        while stands[i].health > 0 && !poisoned && !exiled {
            let Some((attacker, attack, may_hit_hero)) = bound.next() else {
                break;
            };
            if struck_down(&standing, attacker) {
                continue;
            }
            let met = standing.get(attacker.id.as_str());
            if falls_to_first_strike(state, attacker, &stands[i].unit, &stands[i].view, met, &pools, w) {
                if w.best_attack_order_past_taunts {
                    stopped.push((attacker, attack, may_hit_hero));
                }
                continue;
            }
            let keywords = unit_view(state, attacker).keywords;
            let exiling = exiles_what_it_damages(state, attacker, w);
            let pierce = pierces(state, Some(attacker), None);
            // R4064001: a hit that Burns or is Toxic instead deals the Taunt nothing.
            let converts = pools.converts(state, attacker);
            // R3937000: a hit the Taunt's Armor would take whole waits, with no hit and no splash yet; a
            // Divine Shield still takes it, so it still goes in to pop one. R4064001: so does one that
            // converts.
            if w.best_attack_order_past_taunts
                && !stands[i].shield
                && (converts || dealt_to(state, attack, &stands[i], pierce) <= 0)
            {
                stopped.push((attacker, attack, may_hit_hero));
                continue;
            }
            // The hit on the Taunt, worked out before its splash: it lands first (§4.4 step 10), so it and
            // its Trample excess meet the pools first (R4064000). Step 1: a Divine Shield takes the whole
            // hit, one that converts included; step 3a (R4064001): one that converts is the Taunt's
            // counter, no damage. Step 2: the Taunt's Armor comes off each hit, unless it pierces (R346);
            // a hit it takes whole is no damage instance at all (R1361). Step 3b: the pools soak what they
            // have left of the rest, never on an Indestructible Taunt.
            let dealt = if stands[i].shield || converts {
                0
            } else if has_keyword(&stands[i].view.keywords, KeywordKind::Indestructible) {
                dealt_to(state, attack, &stands[i], pierce)
            } else {
                soaked(&mut pool, dealt_to(state, attack, &stands[i], pierce))
            };
            // R4402000: the Taunt's strike back, read on the stand as the hit finds it. The hit destroys the
            // Taunt as the walk below reads it: no shield, some damage, no Indestructible, and its health or
            // more, Poisonous or exiling (R1124), or any on a Fragile Taunt (R5236010; no Taunt is
            // Indestructible, R347). §4.3: a Ranged attacker takes none from a non-Ranged Taunt (R783000), and
            // one with First Strike none from a Taunt without it that its hit destroys (step 1); any other
            // strike back lands even when the hit destroys the Taunt (step 2, R59).
            let fragile = has_keyword(&stands[i].view.keywords, KeywordKind::Fragile);
            let fells = dealt > 0
                && !has_keyword(&stands[i].view.keywords, KeywordKind::Indestructible)
                && (dealt >= stands[i].health
                    || has_keyword(&keywords, KeywordKind::Poisonous)
                    || exiling
                    || fragile);
            let survives = !w.strike_back_survival_read
                || !takes_strike_back(state, attacker, &stands[i].unit)
                || (fells
                    && has_keyword(&keywords, KeywordKind::FirstStrike)
                    && !has_keyword(&stands[i].view.keywords, KeywordKind::FirstStrike))
                || strike_back_spares(
                    state,
                    attacker,
                    &stands[i],
                    standing
                        .entry(attacker.id.as_str())
                        .or_insert_with(|| AttackerStand::of(state, attacker)),
                    &pools,
                    w,
                );
            // R3543003: a Frenzy attacker that destroys the Unit it attacked and survives may attack again.
            // An exiled Taunt is not destroyed (R1124), so it frees none.
            if w.strike_back_survival_read
                && fells
                && survives
                && !exiling
                && unit_has(state, attacker, KeywordKind::Frenzy)
            {
                frenzied = Some((attacker, attack, may_hit_hero));
            }
            // Step 9: what Trample lands beyond the Taunt's health is a hit on the hero (R63).
            if has_keyword(&keywords, KeywordKind::Trample) && dealt > stands[i].health {
                let excess = hero.hit(state, dealt - stands[i].health, pierce);
                total += soaked(&mut pool, excess);
            }
            // The splash belongs to the attack rather than to the hit (R63), so it lands even when the hit on
            // the Taunt itself is stopped below. Only a later Taunt binds: the target takes no splash, and with
            // `w.splash_trample_read` a unit that binds nothing more takes it as the walk left it (R4805000).
            if has_keyword(&keywords, KeywordKind::Cleave) {
                // Combat-only bonuses stay out of the threat model, so the splash is Poisonous from the
                // attacker's own keyword alone (`side_of`).
                let mut from = side_of(state, attacker);
                from.converts = if pools.read {
                    converts_to(state, attacker)
                } else {
                    None
                };
                // R4065001: an exiling splash by these weights' flag, not `side_of`'s `AI_EVAL`.
                from.exiles = exiling;
                let tramples = has_keyword(&keywords, KeywordKind::Trample);
                for neighbour in cleaved_neighbours_with(state, attacker, &stands[i].unit, w.giga_cleave_read)
                {
                    let at = stands.iter().position(|stand| stand.unit.id == neighbour.id);
                    let Some(j) = at.filter(|&j| j > i) else {
                        if w.splash_trample_read && at != Some(i) {
                            let met = bystanders.entry(neighbour.id.clone()).or_insert_with(|| {
                                Some(at.map_or_else(
                                    || TauntStand::of(neighbour.clone(), unit_view(state, &neighbour)),
                                    |j| stands[j].clone(),
                                ))
                            });
                            if let Some(stand) = met.as_mut() {
                                let (to_hero, kills) =
                                    splash_onto(state, &mut hero, &from, attack, tramples, stand, &mut pool);
                                total += to_hero;
                                if kills {
                                    let left = left_behind(state, stand, exiling, w);
                                    *met = left;
                                }
                            }
                        }
                        continue;
                    };
                    // Every stand is a Taunt: only Taunts enter the walk, and a Reborn body without one leaves it.
                    let (to_hero, kills) = splash_onto(
                        state,
                        &mut hero,
                        &from,
                        attack,
                        tramples,
                        &mut stands[j],
                        &mut pool,
                    );
                    total += to_hero;
                    if kills {
                        // §4.5 step 4: a destroyed Reborn neighbour comes back and binds what is left, unless
                        // its body has no Taunt. Only a later stand is ever removed, so `i` stays valid. An
                        // exiled one never comes back (R1124).
                        if !exiling
                            && has_keyword(&stands[j].view.keywords, KeywordKind::Reborn)
                            && let Some((body, view)) = reborn_body(state, &stands[j].unit, w)
                        {
                            stands[j] = TauntStand::of(body, view);
                        } else {
                            let gone = stands.remove(j);
                            // R4805000: a later splash meets its body without Taunt, or nothing.
                            if w.splash_trample_read {
                                bystanders
                                    .insert(gone.unit.id.clone(), left_behind(state, &gone, exiling, w));
                            }
                        }
                    }
                }
            }
            // §4.4 step 1: the shield takes the whole hit.
            if stands[i].shield {
                stands[i].shield = false;
                continue;
            }
            if dealt <= 0 {
                continue;
            }
            // Step 7: Poisonous destroys with any damage dealt, and so does any hit on a Fragile Taunt
            // (R5236010).
            poisoned = has_keyword(&keywords, KeywordKind::Poisonous) || fragile;
            // R1124, R4065001: an exiling hit removes it with any damage dealt.
            exiled = exiling;
            stands[i].health -= dealt;
        }
        unbound.extend(bound);
        // R3937000: a destroyed Taunt frees the attackers that waited on it (a Reborn body binds them again).
        if stands[i].health <= 0 || poisoned || exiled {
            unbound.extend(stopped);
        }
        // R4402000, R3543003: Frenzy's fresh exertion brings its attacker's swings back to `attacks_per_turn`,
        // each with the hit's own hero permission. It lands before a Reborn body comes back, as in the engine.
        if let Some(entry) = frenzied {
            let left = unbound
                .iter()
                .filter(|(attacker, _, _)| attacker.id == entry.0.id)
                .count();
            let fresh = usize::try_from(attacks_per_turn(state, entry.0)).unwrap_or(0);
            unbound.extend(std::iter::repeat_n(entry, fresh.saturating_sub(left)));
        }
        unbound.sort_by_key(|(_, attack, may_hit_hero)| (*may_hit_hero, *attack));
        free = unbound;
        // §4.5 step 4: a destroyed Reborn Taunt comes back and binds what is left.
        if (stands[i].health <= 0 || poisoned)
            && !exiled
            && has_keyword(&stands[i].view.keywords, KeywordKind::Reborn)
            && let Some((body, view)) = reborn_body(state, &stands[i].unit, w)
        {
            stands[i] = TauntStand::of(body, view);
            continue;
        }
        // R4805000: a later splash meets what the walk leaves of a Taunt it destroyed: its body without
        // Taunt, or nothing.
        if w.splash_trample_read && (stands[i].health <= 0 || poisoned || exiled) {
            bystanders.insert(
                stands[i].unit.id.clone(),
                left_behind(state, &stands[i], exiled, w),
            );
        }
        i += 1;
    }

    // R5229000, R3540002: a hit the hero survives adds its source's Burn, ticking once, unpierced, at the
    // turn's end (R4154000). Toxic ticks at the hero's own turn start (R3540001), after the attacks.
    let hero_life = effective_life(state, defender);
    let mut rider_burn: i32 = 0;
    for (attacker, hit, may_hit_hero) in &free {
        // R4064001: a hit that Burns or is Toxic instead deals the hero nothing. R4402000: an attacker a
        // strike back destroyed makes no swing.
        if !may_hit_hero || struck_down(&standing, attacker) || pools.converts(state, attacker) {
            continue;
        }
        let pierce = pierces(state, Some(attacker), None);
        let dealt = soaked(&mut pool, hero.hit(state, *hit, pierce));
        total += dealt;
        if pools.read && w.damage_rider_read && total < hero_life {
            rider_burn = rider_burn.saturating_add(riders_of(state, attacker).after(dealt).0);
        }
    }
    if rider_burn > 0 {
        total += soaked(&mut pool, hero.hit(state, rider_burn, false));
    }
    (total, breaker_behind, cleave_behind)
}

/// §4.4 steps 2 and 3: what a hit of `attack` deals `stand`: its Armor comes off unless the hit pierces (R346),
/// then its own guard's cap (R2179005).
fn dealt_to(state: &GameState, attack: i32, stand: &TauntStand, pierce: bool) -> i32 {
    let after_armor = if pierce {
        attack
    } else {
        (attack - stand.view.armor).max(0)
    };
    unit_damage_cap(state, &stand.unit).map_or(after_armor, |cap| after_armor.min(cap))
}

/// One Cleave splash of `attack` from `from` on `stand` as the walk left it (§4.4 step 10), through `pool`
/// (R4064000); with `tramples`, what it deals beyond the stand's health hits the hero, through the Armor `hero`
/// has left (step 9, R63, R5228000). It pops a shield or takes what it deals off the health. The hero damage,
/// and whether it destroys the stand.
fn splash_onto(
    state: &GameState,
    hero: &mut HeroHits,
    from: &Side,
    attack: i32,
    tramples: bool,
    stand: &mut TauntStand,
    pool: &mut i32,
) -> (i32, bool) {
    let splash = blow(from, attack, from.poisonous, &splashed(state, stand, *pool));
    *pool -= splash.soaked;
    if splash.pops_shield {
        stand.shield = false;
        return (0, false);
    }
    let to_hero = if tramples && splash.dealt > stand.health {
        let excess = hero.hit(state, splash.dealt - stand.health, from.pierce);
        soaked(pool, excess)
    } else {
        0
    };
    if !splash.kills {
        stand.health -= splash.dealt;
    }
    (to_hero, splash.kills)
}

/// The side a Cleave splash meets on `stand`: its tracked shield and health, not the state's, since an
/// earlier splash may already have popped or hurt it, and what the defender's pools have left.
fn splashed(state: &GameState, stand: &TauntStand, pool: i32) -> Side {
    let mut view = stand.view.clone();
    view.health = stand.health;
    Side {
        view,
        shield: stand.shield,
        indestructible: has_keyword(&stand.view.keywords, KeywordKind::Indestructible),
        first_strike: false,
        poisonous: false,
        fragile: has_keyword(&stand.view.keywords, KeywordKind::Fragile),
        pierce: false,
        cap: unit_damage_cap(state, &stand.unit),
        exiles: false,
        converts: None,
        pool,
        riders: Riders::default(),
    }
}

/// R4805000: what a later Cleave splash meets of a unit the walk destroyed. That is the body a Reborn unit
/// comes back as (`reborn_return`, §4.5 step 4), unless it was exiled (R1124); otherwise nothing.
fn left_behind(state: &GameState, stand: &TauntStand, exiled: bool, w: &EvalWeights) -> Option<TauntStand> {
    (!exiled && has_keyword(&stand.view.keywords, KeywordKind::Reborn)).then(|| {
        let (body, view) = reborn_return(state, &stand.unit, w);
        TauntStand::of(body, view)
    })
}

/// R3937000: whether `attacker`'s one hit of `attack` destroys `stand` as the walk left it: no Divine Shield
/// takes it, no First Strike destroys the attacker first, and what gets past the Armor is the stand's
/// health or more, or any of it from a Poisonous attacker, on a Fragile stand (R5236010; no Taunt is
/// Indestructible, R347) or, by `w`'s flag, from one that exiles what it damages (R4065001). With
/// `pools.read`, a hit that converts destroys nothing (R4064001), and the defender's `pool` left soaks what
/// it can first (R4064000).
fn breaks_alone(
    state: &GameState,
    attacker: &CardInstance,
    attack: i32,
    stand: &TauntStand,
    mut pool: i32,
    pools: &WalkPools,
    w: &EvalWeights,
) -> bool {
    if stand.shield
        || pools.converts(state, attacker)
        || falls_to_first_strike(state, attacker, &stand.unit, &stand.view, None, pools, w)
    {
        return false;
    }
    let dealt = dealt_to(state, attack, stand, pierces(state, Some(attacker), None));
    let dealt = if has_keyword(&stand.view.keywords, KeywordKind::Indestructible) {
        dealt
    } else {
        soaked(&mut pool, dealt)
    };
    dealt > 0
        && (dealt >= stand.health
            || has_keyword(&unit_view(state, attacker).keywords, KeywordKind::Poisonous)
            || exiles_what_it_damages(state, attacker, w)
            || has_keyword(&stand.view.keywords, KeywordKind::Fragile))
}

/// R4257000: where in `bound` the first Cleave attacker stands whose one hit destroys `stand` alone
/// (`breaks_alone`) and whose splash, the engine's (`cleaved_neighbours_with`, R3546001), meets a Taunt in
/// `later`, the stands the walk has still to reach, where `stand` or that Taunt is GIGA.
fn first_giga_splash_breaker(
    state: &GameState,
    bound: &[(&CardInstance, i32, bool)],
    stand: &TauntStand,
    later: &[TauntStand],
    pool: i32,
    pools: &WalkPools,
    w: &EvalWeights,
) -> Option<usize> {
    bound.iter().position(|(attacker, attack, _)| {
        cleaved_neighbours_with(state, attacker, &stand.unit, true)
            .iter()
            .any(|neighbour| {
                later
                    .iter()
                    .any(|next| next.unit.id == neighbour.id && (is_giga(&stand.unit) || is_giga(&next.unit)))
            })
            && breaks_alone(state, attacker, *attack, stand, pool, pools, w)
    })
}

/// §4.3 step 1 and R93, as `subsystems::lethal`'s private `falls_to_first_strike` reads it: a First Strike Taunt
/// strikes an attacker without it first, and an attacker that falls there never lands its hit. The strike back runs
/// the §4.4 steps that can stop it (Divine Shield, Armor, which a Pierce Taunt skips, R346, the attacker's own cap,
/// R2179005, Indestructible, the zero rule); a Poisonous Taunt destroys with any damage, any damage destroys
/// a Fragile attacker (R5236010), and by `w`'s flag a Taunt that exiles what it damages removes with any
/// (R4065001; `subsystems::lethal`'s copy does not read the exile).
/// A Ranged attacker takes none from a non-Ranged Taunt (R783000). With `pools.read`, a Taunt whose hits
/// convert destroys nothing (R4064001), and the attacker's whole pool meets its strike back (R4064000).
/// With a `standing` (R4402000), the attacker meets it with the shield and health the walk's earlier strikes
/// back have left it.
fn falls_to_first_strike(
    state: &GameState,
    attacker: &CardInstance,
    taunt: &CardInstance,
    view: &UnitView,
    standing: Option<&AttackerStand>,
    pools: &WalkPools,
    w: &EvalWeights,
) -> bool {
    if pools.converts(state, taunt) {
        return false;
    }
    if view.attack <= 0
        || !has_keyword(&view.keywords, KeywordKind::FirstStrike)
        || !takes_strike_back(state, attacker, taunt)
    {
        return false;
    }
    let mine = unit_view(state, attacker);
    let (shield, health) = standing.map_or(
        (
            has_keyword(&mine.keywords, KeywordKind::DivineShield),
            mine.health,
        ),
        |stand| (stand.shield, stand.health),
    );
    if has_keyword(&mine.keywords, KeywordKind::FirstStrike)
        || shield
        || has_keyword(&mine.keywords, KeywordKind::Indestructible)
    {
        return false;
    }
    let dealt = struck(state, attacker, mine.armor, taunt, view.attack, pools.attacker);
    dealt > 0
        && (has_keyword(&view.keywords, KeywordKind::Poisonous)
            || exiles_what_it_damages(state, taunt, w)
            || has_keyword(&mine.keywords, KeywordKind::Fragile)
            || dealt >= health)
}

/// R4402000: whether `attacker` survives `stand`'s strike back (§4.3; step 1's when the Taunt alone has First
/// Strike, step 2's otherwise), `me` its standing, which the strike back updates: the §4.4 steps it shares
/// with `falls_to_first_strike` (Divine Shield, which it pops, Armor, which a Pierce Taunt skips, R346, the
/// attacker's own cap, R2179005, Indestructible, the zero rule, a Poisonous strike, any strike on a Fragile
/// attacker, R5236010, an exiling one by `w`'s flag, R4065001), and with `pools.read` a Taunt whose hits
/// convert destroying nothing (R4064001) and the attacker's whole pool meeting the strike (R4064000). The
/// caller asks only when one comes (R783000).
fn strike_back_spares(
    state: &GameState,
    attacker: &CardInstance,
    stand: &TauntStand,
    me: &mut AttackerStand,
    pools: &WalkPools,
    w: &EvalWeights,
) -> bool {
    let strike = stand.view.attack;
    if strike <= 0 {
        return true;
    }
    if me.shield {
        me.shield = false;
        return true;
    }
    let mine = unit_view(state, attacker);
    if has_keyword(&mine.keywords, KeywordKind::Indestructible) || pools.converts(state, &stand.unit) {
        return true;
    }
    let dealt = struck(state, attacker, mine.armor, &stand.unit, strike, pools.attacker);
    if dealt <= 0 {
        return true;
    }
    me.health -= dealt;
    me.destroyed = me.health <= 0
        || has_keyword(&stand.view.keywords, KeywordKind::Poisonous)
        || exiles_what_it_damages(state, &stand.unit, w)
        || has_keyword(&mine.keywords, KeywordKind::Fragile);
    !me.destroyed
}

/// R4402000: whether a strike back in the walk has destroyed `attacker`.
fn struck_down(standing: &IndexMap<&str, AttackerStand>, attacker: &CardInstance) -> bool {
    standing
        .get(attacker.id.as_str())
        .is_some_and(|stand| stand.destroyed)
}

/// §4.5 step 4: the body a destroyed Reborn unit comes back as, a reset instance (R78) without Reborn
/// at `REBORN_HEALTH`, and its view. A printed Divine Shield comes back with it; a granted keyword, a
/// buff, or Defense Position's Taunt, is gone. With `w.reborn_body_read` (R4798000) the reset instance is
/// the engine's own (`reborn_body_of`): its keeper's card, on the side it died on (R2618000), and a unit
/// token keeps the X/X it was summoned as (R175); off, it is the unit reset to its owner.
pub(crate) fn reborn_return(
    state: &GameState,
    unit: &CardInstance,
    w: &EvalWeights,
) -> (CardInstance, UnitView) {
    let mut body = if w.reborn_body_read {
        reborn_body_of(state, unit)
    } else {
        let mut body = unit.clone();
        reset_instance(&mut body);
        body
    };
    body.reborn_spent = Some(true);
    body.damage = (unit_view(state, &body).max_health - REBORN_HEALTH).max(0);
    let view = unit_view(state, &body);
    (body, view)
}

/// §4.5 step 4: the body a destroyed Reborn Taunt comes back as (`reborn_return`), or nothing when
/// the body has no Taunt.
fn reborn_body(state: &GameState, taunt: &CardInstance, w: &EvalWeights) -> Option<(CardInstance, UnitView)> {
    let (body, view) = reborn_return(state, taunt, w);
    has_keyword(&view.keywords, KeywordKind::Taunt).then_some((body, view))
}

/// What destroying `unit` takes off the board (#1796): its `unit_worth`, less the worth of the body it
/// comes back as while its Reborn is unspent (§4.5 step 4, `reborn_return`), and less what its Death
/// leaves its controller (`death_price`), whole, as Reborn's body is (R2424000). A spent Reborn is gone
/// from its keywords (§10.4), so such a unit is worth its whole `unit_worth`.
pub fn kill_worth(state: &GameState, unit: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    let worth = unit_worth(state, unit, w, prices) - death_price(state, unit, w, prices);
    if !unit_has(state, unit, KeywordKind::Reborn) {
        return worth;
    }
    let (body, _) = reborn_return(state, unit, w);
    worth - unit_worth(state, &body, w, prices)
}

/// R923003: the sandbox's tool `op` as `seat` uses it on the probe world `state`, one node of `counter`
/// (`simulate`). `None` when the counter refuses it; `Some(None)` when the tool is refused (checked
/// first, so no refusal counts as a failed simulation), the step fails, or it leaves a prompt open or
/// the game over, which the probe neither answers nor prices.
fn sandbox_step(
    state: &GameState,
    seat: PlayerId,
    op: SandboxOp,
    counter: &dyn NodeCounter,
) -> Option<Option<GameState>> {
    if why_sandbox_refused(state, &op).is_err() {
        return Some(None);
    }
    let Ok(next) = simulate(state, seat, &ActionBody::Sandbox { op }, counter, Prices::NONE)? else {
        return Some(None);
    };
    Some((next.pending.is_none() && next.result.is_none()).then_some(next))
}

/// R2424000, R2687000: what `unit`'s Death leaves its controller on `before`, a sandbox (R923000),
/// `unit` a unit or a backrow card: the controller's evaluation after the destroy, which runs its Death,
/// less after its remove, which does not (R923003), less the body a Reborn brings back; R5678001: plus
/// `launch_text_price`'s share for a piece that answers its launch. `None` when the counter is spent;
/// `Some(None)` when the destroy spares the card, or either leaves a prompt open or ends the game.
fn death_probe(
    before: &GameState,
    seat: PlayerId,
    unit: &CardInstance,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let destroy = SandboxOp::Destroy {
        instance_id: unit.id.clone(),
    };
    let mark = exit_mark(before);
    let Some(destroyed) = sandbox_step(before, seat, destroy, counter)? else {
        return Some(None);
    };
    // R174, R2687000: a card that never left the field is one the destroy spared (Indestructible); one
    // back under the same id left all the same: a Reborn body, or a card its own Death returns
    // (Stinkyscape #112 Job Application).
    if !left_field_after(&destroyed, mark, &unit.id) {
        return Some(None);
    }
    let remove = SandboxOp::Remove {
        instance_id: unit.id.clone(),
    };
    let Some(removed) = sandbox_step(before, seat, remove, counter)? else {
        return Some(None);
    };
    let reborn = if unit_has(before, unit, KeywordKind::Reborn) {
        unit_worth(
            before,
            &reborn_return(before, unit, &AI_EVAL).0,
            &AI_EVAL,
            Prices::NONE,
        )
    } else {
        0.0
    };
    let owner = unit.controller;
    let launch = if answers_launch(before, unit) {
        let Some(with) = launch_text_price(&destroyed, owner, counter)? else {
            return Some(None);
        };
        let Some(without) = launch_text_price(&removed, owner, counter)? else {
            return Some(None);
        };
        AI_EVAL.slumber_waiting_share * AI_EVAL.awaken * (with - without)
    } else {
        0.0
    };
    Some(Some(
        evaluate(&destroyed, owner, NextSwing::Enemy, &AI_EVAL)
            - evaluate(&removed, owner, NextSwing::Enemy, &AI_EVAL)
            - reborn
            + launch,
    ))
}

/// R5678001: whether `card` is a `launch_death_def_ids` piece whose face has a "When launched"
/// (`starshipLaunched`, R1852003).
fn answers_launch(state: &GameState, card: &CardInstance) -> bool {
    AI_SEARCH.launch_death_def_ids.contains(&card.def_id.as_str())
        && script_of(state, card)
            .triggers
            .iter()
            .any(|trigger| trigger.on.contains(&GameEventType::StarshipLaunched))
}

/// R5678001: what launching `owner`'s Dormant Starships gives through their text, each against its hookless
/// twin (`awaken_probe`, two nodes a Starship). `None` when the counter is spent.
fn launch_text_price(state: &GameState, owner: PlayerId, counter: &dyn NodeCounter) -> Option<Option<f64>> {
    let mut total = 0.0;
    for starship in units_on_field_of(state, owner)
        .into_iter()
        .filter(|card| is_dormant_starship(card))
    {
        if let Some(price) = awaken_probe(state, starship, counter)? {
            total += price;
        }
    }
    Some(Some(total))
}

/// `card` of `seat`'s hand as it would stand once played: a Unit on its field (`spawn_hand_unit`), a
/// Field Spell set in its backrow (`spawn_hand_field_spell`). `Some(None)` for any other card.
fn spawn_hand_card(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    counter: &dyn NodeCounter,
) -> Option<Option<(GameState, CardInstance)>> {
    match card_type_of_face(world, &card.def_id, card.radiant) {
        CardType::Unit => spawn_hand_unit(world, seat, card, counter),
        CardType::FieldSpell => spawn_hand_field_spell(world, seat, card, counter),
        _ => Some(None),
    }
}

/// Whether `card` is one the hand probes spawn: a Unit or a Field Spell, by the face it holds.
fn stays_once_played(world: &GameState, card: &CardInstance) -> bool {
    matches!(
        card_type_of_face(world, &card.def_id, card.radiant),
        CardType::Unit | CardType::FieldSpell
    )
}

/// R923001: `card`, a Unit in `seat`'s hand, spawned onto `world`'s field (a fresh card of its definition
/// and face) in the zone a summon would take (`first_entry_zone`); on a full unit row the first zone whose
/// pile is a single card is cleared first, by the sandbox's remove. R5309000: one that enters GIGA at the
/// anchor a summon would take (`spawn_hand_giga`). `None` when the counter refuses a step; `Some(None)`
/// when no zone can be made or a tool is refused.
fn spawn_hand_unit(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    counter: &dyn NodeCounter,
) -> Option<Option<(GameState, CardInstance)>> {
    if giga::enters_giga(world, card) {
        return spawn_hand_giga(world, seat, card, Row::Units, counter);
    }
    let cleared;
    let (room, slot) = match first_entry_zone(world, seat, Row::Units) {
        Some(slot) => (world, slot),
        None => {
            let single = slots_of(seat, Row::Units)
                .into_iter()
                .find_map(|slot| match pile_at(world, slot) {
                    Some(pile) if pile.len() == 1 => Some((slot, pile[0].id.clone())),
                    _ => None,
                });
            let Some((slot, top)) = single else {
                return Some(None);
            };
            let Some(state) = sandbox_step(world, seat, SandboxOp::Remove { instance_id: top }, counter)?
            else {
                return Some(None);
            };
            cleared = state;
            (&cleared, slot)
        }
    };
    spawn_at(room, seat, card, slot, counter)
}

/// `card` spawned on `slot` of `room`, a sandbox (one node, `sandbox_step`), and the card standing there.
/// `None` when the counter is spent; `Some(None)` when the spawn is refused.
fn spawn_at(
    room: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    slot: jackioh_engine::ZoneSlot,
    counter: &dyn NodeCounter,
) -> Option<Option<(GameState, CardInstance)>> {
    let spawn = SandboxOp::Spawn {
        player: seat,
        def_id: card.def_id.clone(),
        radiant: card.radiant.then_some(true),
        to: SpawnZone::Field {
            row: slot.row,
            lane: slot.lane,
        },
    };
    let Some(placed) = sandbox_step(room, seat, spawn, counter)? else {
        return Some(None);
    };
    let Some(standing) = card_at(&placed, slot).cloned() else {
        return Some(None);
    };
    Some(Some((placed, standing)))
}

/// R923001, R2565000, R2687000: `card`, a Field Spell in `seat`'s hand, spawned into the backrow zone a
/// play would take (`first_entry_zone`, a fresh card of its definition and face), with the state after
/// it and the card as it stands; R5309000: one that enters GIGA at the anchor a play would take
/// (`spawn_hand_giga`). `None` when the counter refuses the step; `Some(None)` on a full backrow or a
/// refused tool.
fn spawn_hand_field_spell(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    counter: &dyn NodeCounter,
) -> Option<Option<(GameState, CardInstance)>> {
    if giga::enters_giga(world, card) {
        return spawn_hand_giga(world, seat, card, Row::Backrow, counter);
    }
    let Some(slot) = first_entry_zone(world, seat, Row::Backrow) else {
        return Some(None);
    };
    spawn_at(world, seat, card, slot, counter)
}

/// R391, R5309000: the leftmost anchor in `row` of `seat`'s side whose four zones (`giga::spanned_slots`)
/// are each open or emptied by tributing the seat's own Units (`freed_by_tribute`), with the ids of those
/// Units, a GIGA Unit over two of the zones once: at most `tribute` of them. `None` when none is in reach.
fn tribute_anchor(
    world: &GameState,
    seat: PlayerId,
    row: Row,
    tribute: usize,
) -> Option<(jackioh_engine::ZoneSlot, Vec<String>)> {
    let own: Vec<String> = units_on_field_of(world, seat)
        .into_iter()
        .map(|unit| unit.id.clone())
        .collect();
    slots_of(seat, row).into_iter().find_map(|anchor| {
        let mut paid: Vec<String> = Vec::new();
        for slot in giga::spanned_slots(anchor)? {
            if is_open(world, slot) {
                continue;
            }
            if !freed_by_tribute(world, &slot, &own) {
                return None;
            }
            let held = card_at(world, slot).or_else(|| giga::covering(world, slot))?;
            if !paid.contains(&held.id) {
                paid.push(held.id.clone());
            }
        }
        (paid.len() <= tribute).then_some((anchor, paid))
    })
}

/// R5309000: `card`, a card in `seat`'s hand that enters GIGA (R3546002), spawned into `row` at the anchor
/// a play would take (R3546000): the leftmost fit (`giga::entry_anchor`), else the leftmost its Tribute
/// (`tribute_cost_of`) can clear (`tribute_anchor`, R391), those Units removed first by the sandbox, as
/// `spawn_hand_unit` clears a full row's zone. `None` when the counter refuses a step; `Some(None)` when no
/// anchor can be made or a tool is refused.
fn spawn_hand_giga(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    row: Row,
    counter: &dyn NodeCounter,
) -> Option<Option<(GameState, CardInstance)>> {
    let (anchor, paid) = match giga::entry_anchor(world, seat, row) {
        Some(anchor) => (anchor, Vec::new()),
        None => {
            let tribute = usize::try_from(tribute_cost_of(world, card)).unwrap_or(0);
            let Some(found) = tribute_anchor(world, seat, row, tribute) else {
                return Some(None);
            };
            found
        }
    };
    let mut cleared: Option<GameState> = None;
    for instance_id in paid {
        let room = cleared.as_ref().unwrap_or(world);
        let Some(next) = sandbox_step(room, seat, SandboxOp::Remove { instance_id }, counter)? else {
            return Some(None);
        };
        cleared = Some(next);
    }
    spawn_at(cleared.as_ref().unwrap_or(world), seat, card, anchor, counter)
}

/// R2424000, R2687000: `death_probe` for a Unit or a Field Spell in `seat`'s hand, placed on its field
/// (`spawn_hand_unit`) or set in its backrow (`spawn_hand_field_spell`) first.
fn spawned_death_probe(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let Some((placed, spawned)) = spawn_hand_card(world, seat, card, counter)? else {
        return Some(None);
    };
    death_probe(&placed, seat, &spawned, counter)
}

/// R5460000: `before`, a sandbox (R923000), after `seat`'s `play` (`simulate`: one node and what the
/// step costs past it, R4595003). `None` when the counter is spent; `Some(None)` when the play is
/// refused or leaves a prompt open or the game over, which the probe neither answers nor prices.
fn play_probe(
    before: &GameState,
    seat: PlayerId,
    play: &ActionBody,
    counter: &dyn NodeCounter,
) -> Option<Option<GameState>> {
    let Ok(next) = simulate(before, seat, play, counter, Prices::NONE)? else {
        return Some(None);
    };
    Some((next.pending.is_none() && next.result.is_none()).then_some(next))
}

/// R5460000: `death_probe` for `card`, a Unit or a Field Spell in `seat`'s hand, spawned onto `world`
/// first (`spawn_hand_card`) and `play` made after the spawn, since the spawn is a fresh card that holds
/// no keyword. `Some(None)` when the spawn or the play fails or leaves the spawned card no piece.
fn spawned_piece_probe(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    play: &ActionBody,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let Some((placed, spawned)) = spawn_hand_card(world, seat, card, counter)? else {
        return Some(None);
    };
    let Some(cast) = play_probe(&placed, seat, play, counter)? else {
        return Some(None);
    };
    match find_instance(&cast, &spawned.id) {
        Some(now) if is_starship_piece(&cast, now) => death_probe(&cast, seat, now, counter),
        _ => Some(None),
    }
}

/// R5460000, R2566000: the Starship Piece prices a castable Spell in `seat`'s hand would add, probed on
/// `world`, its probe world (R185), after every price `death_prices` listed (`known`), on
/// `AI_PIECE_GRANT_PROBE_NODES` of `counter`'s nodes. Each Spell, one per definition and face, is played
/// once on a sandbox copy (R923000) by its first listed play (`legal_actions`), the step a searched line
/// takes; a face-down set by Cloaked is no such play. An own card that was no piece and had no price, a
/// unit, a backrow card the seat can read or a Unit or Field Spell in its hand, and that is a piece after
/// the play is priced as `death_prices` prices a piece: in place (`death_probe`), or from the hand spawned
/// first and the Spell played again (`spawned_piece_probe`). The key leaves granted keywords out
/// (`DeathPrice::key`), so a line that grants the keyword reads the price, and `death_price` reads none
/// before the grant (`leaves_behind`). A board with no Spell, no such card or no castable Spell spends no
/// node.
fn piece_grant_prices(
    world: &GameState,
    seat: PlayerId,
    known: &[DeathPrice],
    counter: &dyn NodeCounter,
) -> Vec<DeathPrice> {
    let own = &world.players[seat];
    let spells: Vec<&CardInstance> = own
        .hand
        .iter()
        .filter(|card| card_type_of_face(world, &card.def_id, card.radiant) == CardType::Spell)
        .collect();
    if spells.is_empty() {
        return Vec::new();
    }
    let field = active_units_of(world, seat).into_iter().map(|unit| (unit, false));
    let backrow = own
        .backrow
        .iter()
        .flatten()
        .filter(|card| readable_by(world, card, seat) && !is_standing_unit(world, card))
        .map(|card| (card, false));
    let hand = own
        .hand
        .iter()
        .filter(|card| stays_once_played(world, card))
        .map(|card| (card, true));
    let mut prospects: Vec<(DeathPrice, &CardInstance, bool)> = Vec::new();
    for (card, in_hand) in field.chain(backrow).chain(hand) {
        let priced_already =
            known.iter().any(|key| key.is_for(card)) || prospects.iter().any(|(key, _, _)| key.is_for(card));
        if !is_starship_piece(world, card) && !priced_already {
            prospects.push((DeathPrice::key(card), card, in_hand));
        }
    }
    if prospects.is_empty() {
        return Vec::new();
    }
    let legal = legal_actions(world, seat);
    let mut castable: Vec<(&CardInstance, &ActionBody)> = Vec::new();
    for spell in spells {
        let copy = castable
            .iter()
            .any(|(kept, _)| kept.def_id == spell.def_id && kept.radiant == spell.radiant);
        if copy {
            continue;
        }
        let play = legal.iter().find(|action| {
            matches!(
                action,
                ActionBody::Play { instance_id, face_down: None, .. } if *instance_id == spell.id
            )
        });
        if let Some(play) = play {
            castable.push((spell, play));
        }
    }
    if castable.is_empty() {
        return Vec::new();
    }
    let sandbox = sandbox_copy(world);
    let probes = create_sub_counter(counter, AI_PIECE_GRANT_PROBE_NODES);
    let mut priced: Vec<DeathPrice> = Vec::new();
    for (_, play) in castable {
        let Some(cast) = play_probe(&sandbox, seat, play, &probes) else {
            return priced;
        };
        let Some(cast) = cast else {
            continue;
        };
        for (key, card, in_hand) in &prospects {
            if priced.iter().any(|entry| entry.is_for(card)) {
                continue;
            }
            let Some(now) = find_instance(&cast, &card.id).filter(|now| is_starship_piece(&cast, now)) else {
                continue;
            };
            let probed = if *in_hand {
                spawned_piece_probe(&sandbox, seat, card, play, &probes)
            } else {
                death_probe(&cast, seat, now, &probes)
            };
            match probed {
                None => return priced,
                Some(None) => {}
                Some(Some(price)) => priced.push(DeathPrice { price, ..key.clone() }),
            }
        }
    }
    priced
}

/// R2424000, R4024000: the Death prices a decision of `seat`'s passes (`Prices`), probed on `world`, its
/// probe world (R185), each card once for each controller (`DeathPrice::is_for`), so each side's copy is
/// priced on its own board: every unit on either field whose Death is live, the seat's first, then
/// (R2687000) every backrow card with one the seat can read (`readable_by`: never a face-down enemy card),
/// the seat's first, then each Unit and Field Spell in the seat's hand with one (R923001), which is the
/// seat's and so shares the price of the seat's own copy on the board. R2566000: last,
/// each Starship Piece with none, so pieces never take the nodes a Death drew. On a sandbox copy (R923000),
/// automatic turn end off (R345, R82), no price passed (R923003), at most `AI_DEATH_PROBE_NODES` nodes
/// from `counter`. R5460000: and after them all, on `AI_PIECE_GRANT_PROBE_NODES` nodes of its own, each
/// own card a castable hand Spell would make a Starship Piece (`piece_grant_prices`).
pub fn death_prices(world: &GameState, seat: PlayerId, counter: &dyn NodeCounter) -> Vec<DeathPrice> {
    if AI_EVAL.death == 0.0 || world.pending.is_some() || world.result.is_some() {
        return Vec::new();
    }
    let field = active_units_of(world, seat)
        .into_iter()
        .chain(active_units_of(world, seat.opponent()))
        .map(|unit| (unit, false));
    // R2687000: then the backrow cards the seat can read, its own and then the enemy's, never a Unit
    // standing there (one of the units above, R1081000) nor a face-down enemy card (R185).
    let backrow = [seat, seat.opponent()]
        .into_iter()
        .flat_map(|player| world.players[player].backrow.iter().flatten())
        .filter(|card| readable_by(world, card, seat) && !is_standing_unit(world, card))
        .map(|card| (card, false));
    let hand = world.players[seat]
        .hand
        .iter()
        .filter(|card| stays_once_played(world, card))
        .map(|card| (card, true));
    let listed: Vec<(&CardInstance, bool)> = field.chain(backrow).chain(hand).collect();
    let mut candidates: Vec<(DeathPrice, &CardInstance, bool)> = Vec::new();
    for pieces in [false, true] {
        for &(card, in_hand) in &listed {
            let wanted = if pieces {
                is_starship_piece(world, card)
            } else {
                death_hook_of(world, card).is_some()
            };
            if wanted && !candidates.iter().any(|(key, _, _)| key.is_for(card)) {
                candidates.push((DeathPrice::key(card), card, in_hand));
            }
        }
    }
    let known: Vec<DeathPrice> = candidates.iter().map(|(key, _, _)| key.clone()).collect();
    let mut priced = Vec::new();
    if !candidates.is_empty() {
        let sandbox = sandbox_copy(world);
        let probes = create_sub_counter(counter, AI_DEATH_PROBE_NODES);
        for (key, card, in_hand) in candidates {
            let probed = if in_hand {
                spawned_death_probe(&sandbox, seat, card, &probes)
            } else {
                death_probe(&sandbox, seat, card, &probes)
            };
            match probed {
                None => break,
                Some(None) => {}
                Some(Some(price)) => priced.push(DeathPrice { price, ..key }),
            }
        }
    }
    // R5460000: last, on nodes of their own, the pieces a castable hand Spell would make.
    priced.extend(piece_grant_prices(world, seat, &known, counter));
    priced
}

/// R2477000, R2689000: the hooks a turn fires for a card's controller (§6.2, R62): the start and the
/// end of that controller's own turn, then the start of the opponent's, which the opponent's turn
/// queues after its own player's hooks (R68).
const TURN_HOOKS: [HookName; 3] = [
    HookName::StartOfTurn,
    HookName::EndOfTurn,
    HookName::StartOfOpponentTurn,
];

/// A copy of `world` on which no turn ends by itself (R345), for a probe to step.
fn held_copy(world: &GameState) -> GameState {
    let mut start = world.clone();
    for player in PLAYER_IDS {
        start.players[player].auto_end_turn = Some(false);
    }
    start
}

/// `held_copy` of `world` as a sandbox (R923000).
fn sandbox_copy(world: &GameState) -> GameState {
    let mut sandbox = held_copy(world);
    sandbox.sandbox = Some(true);
    sandbox
}

/// R2477000, R3064000: `before` after `step` and the resolution loop (`settle`) that drains what it
/// queued, where the decision stands: under its game's pool hold (R2201001), on the state's own random
/// stream with the cursor written back (CLAUDE.md rule 4), as `reduce` steps a game; and how many events
/// the two emitted (R4595003).
fn settled_after(before: &GameState, step: impl FnOnce(&mut EngineSink<'_>)) -> (GameState, usize) {
    with_pool_hold(before, || {
        let mut next = before.clone();
        sync_fused_scripts(&mut next);
        let mut events: Vec<GameEvent> = Vec::new();
        let mut rng = Rng::new(&next.seed, next.rng_cursor);
        {
            let mut sink = EngineSink::new(&mut next, &mut events, &mut rng);
            step(&mut sink);
            settle(&mut sink, SettleOptions::default());
        }
        next.rng_cursor = rng.cursor();
        (next, events.len())
    })
}

/// `before` after `step` and the resolution loop that drains it (`settled_after`), for one node of
/// `counter`: `None` when the counter refuses it; `Some(None)` when the step panics (`note_sim_panic`),
/// or leaves a prompt open or the game over, which a probe neither answers nor prices.
fn settled_once(
    before: &GameState,
    counter: &dyn NodeCounter,
    step: impl FnOnce(&mut EngineSink<'_>),
) -> Option<Option<GameState>> {
    settled_charging(before, counter, false, step)
}

/// R5247000, R4595003: `settled_once`, then the nodes a simulated step's events cost beyond its one
/// (`events_surcharge`), as many as `counter` still gives: a staged event is a real engine step, whose
/// trigger chain the engine's cap cuts and the probe pays for as the search pays for a step's.
fn settled_charged(
    before: &GameState,
    counter: &dyn NodeCounter,
    step: impl FnOnce(&mut EngineSink<'_>),
) -> Option<Option<GameState>> {
    settled_charging(before, counter, true, step)
}

/// `settled_once`, and with `charged` `settled_charged`.
fn settled_charging(
    before: &GameState,
    counter: &dyn NodeCounter,
    charged: bool,
    step: impl FnOnce(&mut EngineSink<'_>),
) -> Option<Option<GameState>> {
    if !counter.take() {
        return None;
    }
    match catch_unwind(AssertUnwindSafe(|| settled_after(before, step))) {
        Ok((after, events)) => {
            if charged {
                for _ in 0..events_surcharge(events) {
                    if !counter.take() {
                        break;
                    }
                }
            }
            Some((after.pending.is_none() && after.result.is_none()).then_some(after))
        }
        Err(payload) => {
            note_sim_panic(counter, payload.as_ref());
            Some(None)
        }
    }
}

/// What `after` gives `owner` over `before`: its evaluation after less before, and
/// `AI_EVAL.next_turn_mana` for each crystal it gained, which the evaluation does not count.
fn gain_over(after: &GameState, before: &GameState, owner: PlayerId) -> f64 {
    let gained = after.players[owner].mana.current - before.players[owner].mana.current;
    evaluate(after, owner, NextSwing::Enemy, &AI_EVAL) - evaluate(before, owner, NextSwing::Enemy, &AI_EVAL)
        + AI_EVAL.next_turn_mana * f64::from(gained)
}

/// R2477000: what one firing of `holder`'s `hook` on `before` gives its controller (`gain_over`), queued
/// as its controller's turn would queue it (`queue_hook`, R68). One node of `counter`: `None` when the
/// counter refuses it; `Some(None)` when the firing is not priced (`settled_once`).
fn hook_firing_price(
    before: &GameState,
    holder: &TriggerHolder,
    hook: HookName,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let Some(after) = settled_once(before, counter, |sink| {
        queue_hook(sink, holder, hook);
    })?
    else {
        return Some(None);
    };
    Some(Some(gain_over(&after, before, holder.controller)))
}

/// R2477000, R2565000, R2689000: what one firing of each turn hook of `owner`'s card `instance_id`, in
/// its backrow or on its field, gives `owner` on `before`, a sandbox (R923000), as (its start-of-turn
/// and end-of-turn hooks' prices summed, its start-of-the-opponent's-turn hook's) (`hook_firing_price`),
/// each fired on `before` alone. `None` when the counter is spent; `Some(None)` when no hook of it is
/// priced.
fn turn_hook_probe(
    before: &GameState,
    owner: PlayerId,
    instance_id: &str,
    counter: &dyn NodeCounter,
) -> Option<Option<(f64, f64)>> {
    let mut total: Option<(f64, f64)> = None;
    for hook in TURN_HOOKS {
        let Some(holder) = trigger_holders_with_hook(before, hook, Some(owner))
            .into_iter()
            .find(|holder| {
                matches!(holder.zone, TriggerZone::Backrow | TriggerZone::Field)
                    && holder.card.id == instance_id
            })
        else {
            continue;
        };
        if let Some(price) = hook_firing_price(before, &holder, hook, counter)? {
            let (own, opponent) = total.unwrap_or((0.0, 0.0));
            total = Some(if hook == HookName::StartOfOpponentTurn {
                (own, opponent + price)
            } else {
                (own + price, opponent)
            });
        }
    }
    Some(total)
}

/// R2477000, R2565000, R2689000: `turn_hook_probe` for a Field Spell or a Unit in `seat`'s hand, set or
/// placed first (R923001's spawn): a Field Spell as `spawn_hand_field_spell` sets it (a full backrow
/// prices nothing), a Unit as `spawn_hand_unit` does, a card that enters GIGA where a play would anchor it
/// (R5309000; one with no anchor prices nothing).
fn spawned_turn_hook_probe(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    counter: &dyn NodeCounter,
) -> Option<Option<(f64, f64)>> {
    let Some((placed, spawned)) = spawn_hand_card(world, seat, card, counter)? else {
        return Some(None);
    };
    // A Field Spell is no yard: `yard_probe` takes no node for it and adds nothing to its price.
    turn_and_yard_probe(&placed, seat, &spawned.id, counter)
}

/// R3575402: whether `card` is a shipyard (`StaticFlags.starship_yard`, R3539004): a hull that fuses in a
/// random Starship Piece at each start of its controller's turn while it lies Dormant. Read off its
/// definition (`flags_of`), so a shipyard in a hand is one too.
fn is_shipyard(state: &GameState, card: &CardInstance) -> bool {
    flags_of(state, card).starship_yard == Some(true)
}

/// R3575402: whether `card`'s yard fuses a piece into it at its controller's next turn start
/// (`yard_at_turn_start`): a shipyard lying Dormant as a Starship on the field.
fn yard_fires(state: &GameState, card: &CardInstance) -> bool {
    is_dormant_starship(card) && is_shipyard(state, card)
}

/// R3575402, R3539004: what one turn start's fuse of a random Starship Piece into `owner`'s shipyard
/// `instance_id` gives `owner` on `before`, a sandbox (R923000): `owner`'s evaluation after the engine's
/// own yard step (`yard_at_turn_start`, which fuses one piece into each of `owner`'s shipyards) less
/// before, shared among those shipyards. One node of `counter`: `None` when the counter refuses it;
/// `Some(None)` when the card is no firing shipyard, or the step panics, leaves a prompt open or ends the
/// game.
fn yard_probe(
    before: &GameState,
    owner: PlayerId,
    instance_id: &str,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let yards: Vec<&CardInstance> = units_on_field_of(before, owner)
        .into_iter()
        .filter(|card| yard_fires(before, card))
        .collect();
    if !yards.iter().any(|card| card.id == instance_id) {
        return Some(None);
    }
    let Some(after) = settled_once(before, counter, |sink| yard_at_turn_start(sink, owner))? else {
        return Some(None);
    };
    let gained = evaluate(&after, owner, NextSwing::Enemy, &AI_EVAL)
        - evaluate(before, owner, NextSwing::Enemy, &AI_EVAL);
    Some(Some(gained / yards.len() as f64))
}

/// R2477000, R3575402: `turn_hook_probe` on `before`, with the yard's turn-start fuse (`yard_probe`) added
/// to its start-of-turn and end-of-turn prices: a shipyard's "Start of turn: Fuse a random Starship Piece
/// into this" is the engine's step, not a hook, yet it is the card's own turn text. `None` when the
/// counter is spent; `Some(None)` when neither is priced.
fn turn_and_yard_probe(
    before: &GameState,
    owner: PlayerId,
    instance_id: &str,
    counter: &dyn NodeCounter,
) -> Option<Option<(f64, f64)>> {
    let hooks = turn_hook_probe(before, owner, instance_id, counter)?;
    let yard = yard_probe(before, owner, instance_id, counter)?;
    Some(match (hooks, yard) {
        (None, None) => None,
        (hooks, yard) => {
            let (own, opponent) = hooks.unwrap_or((0.0, 0.0));
            Some((own + yard.unwrap_or(0.0), opponent))
        }
    })
}

/// R2477000, R2565000, R2689000, R4024000, R5436000: the turn-hook prices a decision of `seat`'s passes
/// (`Prices`), probed on `world` (R185), each card once for each controller and once for each set of End
/// of turn abilities it was granted (`TurnHookPrice::is_for`), so each side's copy is priced on its own
/// board and a granted copy apart from a bare one, the seat's own copies first: its field and backrow
/// cards with a turn hook (`TURN_HOOKS`, a start-of-the-opponent's-turn hook among them, and a granted End
/// of turn, R5237006), then the enemy's units and the backrow cards the seat can read (`readable_by`), each
/// priced as its controller's, then each Field Spell or Unit in the seat's hand with one (R923001), which
/// shares the price of the seat's own copy on the board that holds no granted End of turn (a hand card
/// holds none, R78). Probed as `death_prices` is, at most `AI_TURN_HOOK_PROBE_NODES` nodes from `counter`.
pub fn turn_hook_prices(world: &GameState, seat: PlayerId, counter: &dyn NodeCounter) -> Vec<TurnHookPrice> {
    if AI_EVAL.turn_hook == 0.0 || world.pending.is_some() || world.result.is_some() {
        return Vec::new();
    }
    let board: Vec<(PlayerId, CardInstance)> = [seat, seat.opponent()]
        .into_iter()
        .flat_map(|owner| {
            TURN_HOOKS
                .into_iter()
                .flat_map(move |hook| trigger_holders_with_hook(world, hook, Some(owner)))
        })
        .filter(|holder| match holder.zone {
            TriggerZone::Field => true,
            TriggerZone::Backrow => readable_by(world, &holder.card, seat),
            _ => false,
        })
        .map(|holder| (holder.controller, holder.card))
        // R3575402: then each shipyard lying Dormant on either field, whose turn-start fuse is no hook.
        .chain([seat, seat.opponent()].into_iter().flat_map(|owner| {
            units_on_field_of(world, owner)
                .into_iter()
                .filter(|card| yard_fires(world, card))
                .map(move |card| (owner, card.clone()))
        }))
        .collect();
    let hand = world.players[seat]
        .hand
        .iter()
        .filter(
            |card| match card_type_of_face(world, &card.def_id, card.radiant) {
                CardType::Unit => has_turn_hook(world, card) || is_shipyard(world, card),
                CardType::FieldSpell => has_turn_hook(world, card),
                _ => false,
            },
        )
        .map(|card| (seat, card, true));
    let mut candidates: Vec<(TurnHookPrice, PlayerId, &CardInstance, bool)> = Vec::new();
    for (owner, card, in_hand) in board
        .iter()
        .map(|(owner, card)| (*owner, card, false))
        .chain(hand)
    {
        if !candidates.iter().any(|(key, _, _, _)| key.is_for(card)) {
            candidates.push((TurnHookPrice::key(card), owner, card, in_hand));
        }
    }
    if candidates.is_empty() {
        return Vec::new();
    }
    let sandbox = sandbox_copy(world);
    let probes = create_sub_counter(counter, AI_TURN_HOOK_PROBE_NODES);
    let mut priced = Vec::new();
    for (key, owner, card, in_hand) in candidates {
        let probed = if in_hand {
            spawned_turn_hook_probe(&sandbox, seat, card, &probes)
        } else {
            turn_and_yard_probe(&sandbox, owner, &card.id, &probes)
        };
        match probed {
            None => break,
            Some(None) => {}
            Some(Some((price, opponent_turn))) => priced.push(TurnHookPrice {
                price,
                opponent_turn,
                ..key
            }),
        }
    }
    priced
}

/// R2564000: `before` after `player` ends its turn, one node of `counter` (`simulate`, which answers
/// the other seat's prompts on the way), when that reaches the other player's main phase with no prompt
/// open and the game on. `None` when the counter is spent; `Some(None)` when the turn end fails or
/// reaches anything else: `player`'s own prompt, an extra turn, the game's end.
fn next_turn(before: &GameState, player: PlayerId, counter: &dyn NodeCounter) -> Option<Option<GameState>> {
    let Ok(next) = simulate(before, player, &ActionBody::EndTurn, counter, Prices::NONE)? else {
        return Some(None);
    };
    Some(in_own_main(&next, player.opponent()).then_some(next))
}

/// Whether `player` stands in its own main phase with no prompt open and the game on.
fn in_own_main(state: &GameState, player: PlayerId) -> bool {
    state.pending.is_none() && state.result.is_none() && state.active == player && state.phase == Phase::Main
}

/// R2564000: what the use of `unit`'s Activate that took `turn` to `after` gives its controller: the
/// controller's evaluation after it less before it, and `AI_EVAL.next_turn_mana` per crystal it gained
/// (less per crystal spent). `None` when the use leaves a prompt open, ends the game, takes the card off
/// the field, or gives nothing.
fn use_price(turn: &GameState, after: &GameState, unit: &CardInstance) -> Option<f64> {
    if after.pending.is_some() || after.result.is_some() {
        return None;
    }
    // R3575404: a Dormant card's one ability is its awakening (R1839002), whose whole point is that the
    // card changes: a shipyard's launch exiles the hull and stands a Starship in its place (R3539004).
    // So the card it leaves is what the evaluation reads, not the instance that used it.
    let wakes = acts_to_awaken(turn, unit);
    if !wakes && !find_instance(after, &unit.id).is_some_and(|card| card.zone.z() == ZoneName::Field) {
        return None;
    }
    let price = gain_over(after, turn, unit.controller);
    (price > 0.0).then_some(price)
}

/// R2564000, R2603000: prices into `priced` the best use of each of `controller`'s cards with an Activate
/// on `turn`, the start of its turn (`activate_sources`), tried as the opponent's reply tries them
/// (`visible_activation`: only a card acting face-up that is none of `hidden`) and priced by `use_price`,
/// each card once (`ActivationPrice::is_for`), a use's own Discover at its best answer (R5678000).
/// `false` when the counter is spent.
fn price_uses(
    turn: &GameState,
    controller: PlayerId,
    hidden: &IndexSet<String>,
    counter: &dyn NodeCounter,
    tried: &mut Vec<ActivationPrice>,
    priced: &mut Vec<ActivationPrice>,
) -> bool {
    let legal = legal_actions(turn, controller);
    for unit in activate_sources(turn, controller) {
        if hidden.contains(&unit.id)
            || tried.iter().any(|key| key.is_for(unit))
            || subsystems::abilities_of(turn, unit).is_empty()
        {
            continue;
        }
        tried.push(ActivationPrice::key(unit));
        let uses: Vec<ActionBody> = legal
            .iter()
            .filter(|action| matches!(action, ActionBody::Activate { instance_id, .. } if *instance_id == unit.id))
            .cloned()
            .collect();
        if uses.is_empty() {
            continue;
        }
        match answered_activation(turn, controller.opponent(), &uses, hidden, counter, Prices::NONE) {
            Known::Cut => return false,
            Known::Nothing => {}
            Known::Played(after) => {
                if let Some(price) = use_price(turn, &after, unit) {
                    priced.push(ActivationPrice {
                        price,
                        ..ActivationPrice::key(unit)
                    });
                }
            }
        }
    }
    true
}

/// R2564000, R2603000: the cards of `player`'s whose Activates the probes try, in this order: each unit
/// acting on its field (`active_units_of`: never a Dormant card), then each card acting face-up in its
/// backrow (`is_acting_on_field`: never a face-down card), a Field Spell among them, but for a Unit
/// standing there, which is one of its units already (R1081000).
fn activate_sources(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let mut cards = active_units_of(state, player);
    // R3575404: then each Dormant card acting for its awakening alone (`acts_to_awaken`, R1839002): the
    // launch of a Dormant Starship (R1852003) and the `wakesBy` ability a hull's text names (R3539000),
    // which `active_units_of` leaves out with every other Dormant card (R1839000).
    cards.extend(
        units_on_field_of(state, player)
            .into_iter()
            .filter(|card| acts_to_awaken(state, card)),
    );
    cards.extend(
        state.players[player]
            .backrow
            .iter()
            .flatten()
            .filter(|card| !is_standing_unit(state, card) && subsystems::is_acting_on_field(state, card)),
    );
    cards
}

/// R2564000, R2603000: whether any card the probes would try for `player` (`activate_sources`) has an
/// ability to use (`abilities_of`).
fn has_activate_card(world: &GameState, player: PlayerId) -> bool {
    activate_sources(world, player)
        .into_iter()
        .any(|card| !subsystems::abilities_of(world, card).is_empty())
}

/// R2564000, R2688000: how `probe_turns` prices a player's cards at the start of its turn (`price_uses`,
/// `price_attacks`); `false` when the counter is spent.
type PriceTurn<P> =
    fn(&GameState, PlayerId, &IndexSet<String>, &dyn NodeCounter, &mut Vec<P>, &mut Vec<P>) -> bool;

/// R2564000, R2603000, R2688000: the two turns `activation_prices` and `attack_hook_prices` walk on
/// `start`: `seat` ends its turn and `price` prices the enemy's cards at the start of the enemy's; then,
/// when `own` (the seat has a card to price), the enemy ends that turn and the seat's are priced at the
/// start of its next one. A turn the pass does not reach prices nothing, and nor does any turn after it.
fn probe_turns<P>(
    start: &GameState,
    seat: PlayerId,
    own: bool,
    counter: &dyn NodeCounter,
    price: PriceTurn<P>,
) -> Vec<P> {
    let hidden = hidden_card_ids(start, seat);
    let (mut tried, mut priced) = (Vec::new(), Vec::new());
    let enemy = seat.opponent();
    let Some(Some(enemy_turn)) = next_turn(start, seat, counter) else {
        return priced;
    };
    if !price(&enemy_turn, enemy, &hidden, counter, &mut tried, &mut priced) || !own {
        return priced;
    }
    if let Some(Some(own_turn)) = next_turn(&enemy_turn, enemy, counter) {
        price(&own_turn, seat, &hidden, counter, &mut tried, &mut priced);
    }
    priced
}

/// R2564000, R2688000: the root probe `activation_prices` and `attack_hook_prices` share. Nothing is
/// priced, and no node is spent, at a zero `weight`, while a prompt is open, once the game is over,
/// outside `seat`'s own main phase, or when `has` holds on neither field; else `price` runs over
/// `probe_turns` on a copy with both players' automatic turn end off (R345), within `nodes` of `counter`.
fn root_prices<P>(
    world: &GameState,
    seat: PlayerId,
    counter: &dyn NodeCounter,
    weight: f64,
    has: fn(&GameState, PlayerId) -> bool,
    nodes: usize,
    price: PriceTurn<P>,
) -> Vec<P> {
    if weight == 0.0 || !in_own_main(world, seat) {
        return Vec::new();
    }
    let own = has(world, seat);
    if !own && !has(world, seat.opponent()) {
        return Vec::new();
    }
    let start = held_copy(world);
    let probes = create_sub_counter(counter, nodes);
    probe_turns(&start, seat, own, &probes, price)
}

/// R2564000, R2603000: the activation prices a decision of `seat`'s passes (`Prices`), probed on `world`
/// (R185): one use of the Activate of each unit acting on either field and each card acting face-up in
/// either backrow, each once. The enemy's are tried at the start of its next turn, the seat's at the start
/// of its own (`probe_turns`), so a use already spent this turn hides nothing. Automatic turn end off
/// (R345), no price passed, at most `AI_ACTIVATION_PROBE_NODES` nodes.
pub fn activation_prices(
    world: &GameState,
    seat: PlayerId,
    counter: &dyn NodeCounter,
) -> Vec<ActivationPrice> {
    let mut priced = root_prices(
        world,
        seat,
        counter,
        AI_EVAL.activation,
        has_activate_card,
        AI_ACTIVATION_PROBE_NODES,
        price_uses,
    );
    rekeyed_activation_prices(world, seat, counter, &mut priced);
    priced
}

/// R3575400, R923001: adds to `priced` one use of the Activate of each Unit and Field Spell in `seat`'s
/// own hand with one (`abilities_of`) whose card it has no price for, as `probe_turns` prices a card
/// already on the field: on a sandbox copy of `world` the card is spawned where a play would put it
/// (`spawn_hand_unit`, `spawn_hand_field_spell`), the seat ends its turn and then the enemy (`next_turn`),
/// and its uses are tried at the start of the seat's next turn (`price_uses`, every other card of the
/// seat's already tried). So a play whose worth is the Activate it leaves reads it as soon as the play is
/// made, not only once the card has stood through a turn. Nothing is priced at a zero `activation`
/// weight, while a prompt is open, once the game is over or outside the seat's own main phase, as
/// `root_prices`; at most `AI_HAND_ACTIVATION_PROBE_NODES` nodes of `counter`. It never reads the enemy's
/// hand.
fn rekeyed_activation_prices(
    world: &GameState,
    seat: PlayerId,
    counter: &dyn NodeCounter,
    priced: &mut Vec<ActivationPrice>,
) {
    if AI_EVAL.activation == 0.0 || !in_own_main(world, seat) {
        return;
    }
    // R3575404: the seat's own Dormant cards acting for their awakening, whose definition the probe's
    // two turns may change under them (a shipyard fuses a piece in, R3539004), then R3575400's hand
    // cards. Both are priced here, not by `price_uses`'s own key, because the card the decision's lines
    // hold is the card as it stands now.
    let sleepers = units_on_field_of(world, seat)
        .into_iter()
        .filter(|card| acts_to_awaken(world, card));
    let mut cards: Vec<&CardInstance> = Vec::new();
    let hand = world.players[seat].hand.iter();
    for card in sleepers.chain(hand.filter(|card| stays_once_played(world, card))) {
        if !subsystems::abilities_of(world, card).is_empty()
            && !priced.iter().any(|entry| entry.is_for(card))
            && !cards.iter().any(|seen| ActivationPrice::key(seen).is_for(card))
        {
            cards.push(card);
        }
    }
    if cards.is_empty() {
        return;
    }
    let sandbox = sandbox_copy(world);
    let hidden = hidden_card_ids(world, seat);
    let probes = create_sub_counter(counter, AI_HAND_ACTIVATION_PROBE_NODES);
    for card in cards {
        // A card already on the field is probed where it stands; a hand card is spawned first (R923001).
        let spawned = if card.zone.z() == ZoneName::Field {
            Some(Some((sandbox.clone(), card.clone())))
        } else {
            spawn_hand_card(&sandbox, seat, card, &probes)
        };
        let Some(spawned) = spawned else {
            return;
        };
        let Some((placed, unit)) = spawned else {
            continue;
        };
        // Only the spawned card is tried.
        let Some((price, cut)) = uses_two_turns_on(&placed, seat, &unit.id, &hidden, &probes) else {
            return;
        };
        // R3575400: the price is the hand card's, keyed by the card as the seat would play it: by its
        // own definition, not the one the probe's two turns made of it (a shipyard that fused a piece
        // in, R3539004). A line whose reply runs the seat's turn start holds that fused card, which reads
        // this entry through its hull (`priced_entry`, R5156000).
        if let Some(price) = price {
            priced.push(ActivationPrice {
                price,
                ..ActivationPrice::key(card)
            });
        }
        if cut {
            return;
        }
    }
}

/// Two turn ends on from `from`, then the uses of the card `id` alone, every other card of the seat's
/// marked tried: the best of their prices, if it has a use, and whether the probes ran out pricing them.
/// `None` when they ran out on the way there; no price and no cut where a turn would not end.
fn uses_two_turns_on(
    from: &GameState,
    seat: PlayerId,
    id: &str,
    hidden: &IndexSet<String>,
    probes: &dyn NodeCounter,
) -> Option<(Option<f64>, bool)> {
    let Some(enemy_turn) = next_turn(from, seat, probes)? else {
        return Some((None, false));
    };
    let Some(own_turn) = next_turn(&enemy_turn, seat.opponent(), probes)? else {
        return Some((None, false));
    };
    let mut tried: Vec<ActivationPrice> = activate_sources(&own_turn, seat)
        .into_iter()
        .filter(|other| other.id != id)
        .map(ActivationPrice::key)
        .collect();
    let mut fresh: Vec<ActivationPrice> = Vec::new();
    let cut = !price_uses(&own_turn, seat, hidden, probes, &mut tried, &mut fresh);
    Some((fresh.into_iter().map(|entry| entry.price).reduce(f64::max), cut))
}

/// R4197000: the card `seat`'s own open prompt resumes on (`resume.instance_id`) when it is one of the
/// seat's cards the probes try (`activate_sources`) and its face declares an Activate (`script_of`), as
/// #98 Heroic Power's does while its Cry's Discover of a power is open (R3134002). `None` at a prompt
/// that is not the seat's, or whose card is anything else: a Spell's, a hand card's, a card with no
/// Activate.
fn prompt_card(world: &GameState, seat: PlayerId) -> Option<&CardInstance> {
    let pending = world
        .pending
        .as_ref()
        .filter(|pending| pending.player_id == seat)?;
    let id = pending.resume.instance_id.as_deref()?;
    activate_sources(world, seat)
        .into_iter()
        .find(|card| card.id == id)
        .filter(|card| !script_of(world, *card).activations.is_empty())
}

/// R4197000, R3575400: the activation prices a decision at `seat`'s own open prompt passes for the power
/// each answer leaves the prompt's card (`prompt_card`), so a pick that lasts the game reads what each
/// power keeps giving. Each answer `legal_actions` lists is played once on a copy of `world`, in
/// `action_key` order, with both players' automatic turn end off (R345); where it leaves the seat's own
/// main phase with no prompt open and the card holding a power it did not hold before, the seat ends its
/// turn and then the enemy (`next_turn`), and the card's uses alone are tried at the start of the seat's
/// next turn (`price_uses`), as R3575400 prices a hand card. The price is keyed by the card as the answer
/// leaves it, its power included (`ActivationPrice::key`). Nothing is priced, and no node spent, at a
/// zero `activation` weight, once the game is over, outside the seat's own main phase, or at any prompt
/// whose card is not `prompt_card`; an answer that fails, leaves a prompt open, leaves the card's power
/// as it was, or that the nodes do not reach prices nothing. At most `AI_PROMPT_ACTIVATION_PROBE_NODES`
/// nodes of `counter`.
pub fn prompt_activation_prices(
    world: &GameState,
    seat: PlayerId,
    counter: &dyn NodeCounter,
) -> Vec<ActivationPrice> {
    let mut priced: Vec<ActivationPrice> = Vec::new();
    if AI_EVAL.activation == 0.0
        || world.result.is_some()
        || world.active != seat
        || world.phase != Phase::Main
    {
        return priced;
    }
    let Some(card) = prompt_card(world, seat) else {
        return priced;
    };
    let mut answers: Vec<ActionBody> = legal_actions(world, seat)
        .into_iter()
        .filter(|action| matches!(action, ActionBody::Answer { .. }))
        .collect();
    answers.sort_by_cached_key(action_key);
    // R345: automatic turn end off before the answer, else a pick that leaves nothing to play ends the
    // turn inside the answer's own reduce.
    let start = held_copy(world);
    let hidden = hidden_card_ids(world, seat);
    let probes = create_sub_counter(counter, AI_PROMPT_ACTIVATION_PROBE_NODES);
    for answer in &answers {
        let answered = match simulate(&start, seat, answer, &probes, Prices::NONE) {
            None => break,
            Some(Err(_)) => continue,
            Some(Ok(answered)) => answered,
        };
        if !in_own_main(&answered, seat) {
            continue;
        }
        let Some(now) = activate_sources(&answered, seat)
            .into_iter()
            .find(|other| other.id == card.id)
        else {
            continue;
        };
        if held_power(now).is_none()
            || held_power(now) == held_power(card)
            || priced.iter().any(|entry| entry.is_for(now))
        {
            continue;
        }
        // As `rekeyed_activation_prices`: two turn ends, the card's uses alone.
        let Some((price, cut)) = uses_two_turns_on(&answered, seat, &now.id, &hidden, &probes) else {
            break;
        };
        if let Some(price) = price {
            priced.push(ActivationPrice {
                price,
                ..ActivationPrice::key(now)
            });
        }
        if cut {
            break;
        }
    }
    priced
}

/// R4811000: the keywords `held` lists that `kept` does not, one for each entry `kept` lacks (two Armor
/// entries are two, as §6.1 sums them): what a Vanilla copy of a unit loses of the keywords it holds.
fn keywords_lost(held: &[Keyword], kept: &[Keyword]) -> Vec<Keyword> {
    let mut left = kept.to_vec();
    let mut lost = Vec::new();
    for keyword in held {
        match left.iter().position(|other| other == keyword) {
            Some(at) => {
                left.remove(at);
            }
            None => lost.push(keyword.clone()),
        }
    }
    lost
}

/// R2688000, R4811000: `turn` with `unit` as its hookless twin, and the keywords the twin was granted:
/// the twin is Vanilla (§6.3), so `script_of` runs none of its text and neither of its attack hooks
/// fires (nor its wake trigger, R3064000), and it is granted the keywords it prints, as tuning leaves
/// them (`face_of`), then every keyword the unit holds (`unit_view`) that this Vanilla copy does not
/// (`keywords_lost`), a "your Units have X" lend among them, which no Vanilla card takes (R1859007), so
/// it fights as itself. A unit already Vanilla runs no text: it is its own twin, granted nothing.
fn hookless_twin(turn: &GameState, unit: &CardInstance) -> (GameState, Vec<Keyword>) {
    let mut twin = turn.clone();
    if unit.vanilla {
        return (twin, Vec::new());
    }
    let mut granted = face_of(turn, unit).keywords;
    if let Some(card) = find_instance_mut(&mut twin, &unit.id) {
        card.granted_keywords.extend(granted.iter().cloned());
        card.vanilla = true;
    }
    let lost = find_instance(&twin, &unit.id)
        .map(|card| keywords_lost(&unit_view(turn, unit).keywords, &unit_view(&twin, card).keywords))
        .unwrap_or_default();
    if let Some(card) = find_instance_mut(&mut twin, &unit.id) {
        card.granted_keywords.extend(lost.iter().cloned());
    }
    granted.extend(lost);
    (twin, granted)
}

/// R2688000, R4811000: `after`, the hookless twin's attack, with the unit's text given back before it
/// is scored: Vanilla as the unit was (off, unless it was Vanilla already), and the keywords the twin
/// was granted (`hookless_twin`) taken off again, one of each, so its Brittle, its lent keywords, its
/// auras and its set stats read on both sides of the price as they do on the unit's own. A twin the
/// attack took off the field has nothing to give back.
fn with_text_back(mut after: GameState, unit: &CardInstance, granted: &[Keyword]) -> GameState {
    if let Some(card) = find_instance_mut(&mut after, &unit.id) {
        card.vanilla = unit.vanilla;
        for keyword in granted {
            if let Some(at) = card
                .granted_keywords
                .iter()
                .position(|granted| granted == keyword)
            {
                card.granted_keywords.remove(at);
            }
        }
    }
    after
}

/// R2688000: the attack the probe plays for `unit`, of those `legal_actions` lists (`legal`): on the
/// enemy hero where the rules allow it, else the first target listed. `None` when it has no attack.
fn probe_attack(legal: &[ActionBody], unit: &CardInstance) -> Option<ActionBody> {
    let hero = format!("hero-{}", unit.controller.opponent().as_str());
    let attacks: Vec<&ActionBody> = legal
        .iter()
        .filter(|action| matches!(action, ActionBody::Attack { attacker_id, .. } if *attacker_id == unit.id))
        .collect();
    let on_hero = attacks
        .iter()
        .copied()
        .find(|action| matches!(action, ActionBody::Attack { target_id, .. } if *target_id == hero));
    on_hero.or(attacks.first().copied()).cloned()
}

/// R2688000: what `unit`'s `attack` on `turn`, the start of its controller's turn, gives its controller
/// through its attack hooks: its evaluation after it less after the same attack by its hookless twin
/// (`with_text_back`), plus `AI_EVAL.next_turn_mana` per crystal gained over the twin, which the
/// evaluation does not count. Signed: a costly hook is a debt. `None` when the counter is spent;
/// `Some(None)` when either attack is refused or leaves a prompt open or the game over.
fn attack_hook_probe(
    turn: &GameState,
    unit: &CardInstance,
    attack: &ActionBody,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let owner = unit.controller;
    let settled = |after: &GameState| after.pending.is_none() && after.result.is_none();
    let Ok(hooked) = simulate(turn, owner, attack, counter, Prices::NONE)? else {
        return Some(None);
    };
    if !settled(&hooked) {
        return Some(None);
    }
    let (twin, granted) = hookless_twin(turn, unit);
    let Ok(plain) = simulate(&twin, owner, attack, counter, Prices::NONE)? else {
        return Some(None);
    };
    if !settled(&plain) {
        return Some(None);
    }
    let plain = with_text_back(plain, unit, &granted);
    Some(Some(gain_over(&hooked, &plain, owner)))
}

/// R2688000: prices into `priced` the next attack of each of `controller`'s units with an attack hook
/// on `turn`, the start of its turn, but none of `hidden`, each card once (`tried`): the attack
/// `probe_attack` picks, priced by `attack_hook_probe` and kept signed, 0 included. `false` when the
/// counter is spent.
fn price_attacks(
    turn: &GameState,
    controller: PlayerId,
    hidden: &IndexSet<String>,
    counter: &dyn NodeCounter,
    tried: &mut Vec<AttackHookPrice>,
    priced: &mut Vec<AttackHookPrice>,
) -> bool {
    let legal = legal_actions(turn, controller);
    for unit in active_units_of(turn, controller) {
        if hidden.contains(&unit.id)
            || tried.iter().any(|key| key.is_for(unit))
            || !has_attack_hook(turn, unit)
        {
            continue;
        }
        tried.push(AttackHookPrice::key(unit));
        let Some(attack) = probe_attack(&legal, unit) else {
            continue;
        };
        match attack_hook_probe(turn, unit, &attack, counter) {
            None => return false,
            Some(None) => {}
            Some(Some(price)) => priced.push(AttackHookPrice {
                price,
                ..AttackHookPrice::key(unit)
            }),
        }
    }
    true
}

/// R2688000: whether any unit acting on `player`'s field (`active_units_of`) has an attack hook.
fn has_attack_hook_unit(world: &GameState, player: PlayerId) -> bool {
    active_units_of(world, player)
        .into_iter()
        .any(|unit| has_attack_hook(world, unit))
}

/// R2688000: the attack-hook prices a decision of `seat`'s passes (`Prices`), probed on `world` (R185):
/// one attack of each unit acting on either field with an attack hook, each once, against the same attack
/// by its hookless twin, at the start of its controller's next turn (`probe_turns`), so an attack already
/// made this turn hides nothing. Automatic turn end off (R345), no price passed, at most
/// `AI_ATTACK_HOOK_PROBE_NODES` nodes.
pub fn attack_hook_prices(
    world: &GameState,
    seat: PlayerId,
    counter: &dyn NodeCounter,
) -> Vec<AttackHookPrice> {
    root_prices(
        world,
        seat,
        counter,
        AI_EVAL.attack_hook,
        has_attack_hook_unit,
        AI_ATTACK_HOOK_PROBE_NODES,
        price_attacks,
    )
}

/// R3064000: `before` after its Dormant card `instance_id` wakes (`awaken_card`) and `settled_after`
/// drains its trigger. One node of `counter`: `None` when the counter refuses it; `Some(None)` when the
/// wake panics (`note_sim_panic`), or leaves a prompt open or the game over, which the probe neither
/// answers nor prices.
fn wake_once(before: &GameState, instance_id: &str, counter: &dyn NodeCounter) -> Option<Option<GameState>> {
    settled_once(before, counter, |sink| {
        awaken_card(sink, instance_id);
    })
}

/// R3064000: what `unit`'s awakening on `before`, a sandbox (R923000), gives its controller through its
/// wake trigger: the controller's evaluation after it wakes less after its hookless twin wakes
/// (`hookless_twin`, its text given back before it is scored, `with_text_back`), plus
/// `AI_EVAL.next_turn_mana` per crystal gained over the twin, which the evaluation does not count.
/// Signed: a costly trigger is a debt. Two nodes; `None` when the counter is spent, `Some(None)` when
/// either wake is not priced (`wake_once`).
fn awaken_probe(before: &GameState, unit: &CardInstance, counter: &dyn NodeCounter) -> Option<Option<f64>> {
    let owner = unit.controller;
    let Some(hooked) = wake_once(before, &unit.id, counter)? else {
        return Some(None);
    };
    let (twin, granted) = hookless_twin(before, unit);
    let Some(plain) = wake_once(&twin, &unit.id, counter)? else {
        return Some(None);
    };
    let plain = with_text_back(plain, unit, &granted);
    Some(Some(gain_over(&hooked, &plain, owner)))
}

/// R3064000, R923001: `awaken_probe` for `card`, a Unit in `seat`'s hand, placed on its field first
/// (`spawn_hand_unit`). One that does not enter Dormant prices nothing.
fn spawned_awaken_probe(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let Some((placed, unit)) = spawn_hand_unit(world, seat, card, counter)? else {
        return Some(None);
    };
    if !is_slumbering(&unit) {
        return Some(None);
    }
    awaken_probe(&placed, &unit, counter)
}

/// R3064000: the awakening prices a decision of `seat`'s passes (`Prices`), probed on `world`, its probe
/// world (R185), each card once: every Dormant card on the seat's field with a wake trigger
/// (`has_wake_trigger`), then every one on the enemy's, whose status and face are public, each as its
/// controller's, then each Unit in the seat's own hand with one, placed first (R923001). It never reads
/// the enemy's hand. Each wake is priced against its hookless twin's (`awaken_probe`). On a sandbox copy
/// (R923000), automatic turn end off (R345), no price passed, at most `AI_AWAKEN_PROBE_NODES` nodes from
/// `counter`, and none when no card has a wake trigger.
pub fn awaken_prices(world: &GameState, seat: PlayerId, counter: &dyn NodeCounter) -> Vec<AwakenPrice> {
    if AI_EVAL.awaken == 0.0 || world.pending.is_some() || world.result.is_some() {
        return Vec::new();
    }
    let field = [seat, seat.opponent()]
        .into_iter()
        .flat_map(|player| units_on_field_of(world, player))
        .filter(|unit| is_slumbering(unit) && has_wake_trigger(world, unit))
        .map(|unit| (unit, false));
    let hand = world.players[seat]
        .hand
        .iter()
        .filter(|card| {
            card_type_of_face(world, &card.def_id, card.radiant) == CardType::Unit
                && has_wake_trigger(world, card)
        })
        .map(|card| (card, true));
    let mut candidates: Vec<(AwakenPrice, &CardInstance, bool)> = Vec::new();
    for (card, in_hand) in field.chain(hand) {
        if !candidates.iter().any(|(key, _, _)| key.is_for(card)) {
            candidates.push((AwakenPrice::key(card), card, in_hand));
        }
    }
    if candidates.is_empty() {
        return Vec::new();
    }
    let sandbox = sandbox_copy(world);
    let probes = create_sub_counter(counter, AI_AWAKEN_PROBE_NODES);
    let mut priced = Vec::new();
    for (key, card, in_hand) in candidates {
        let probed = if in_hand {
            spawned_awaken_probe(&sandbox, seat, card, &probes)
        } else {
            awaken_probe(&sandbox, card, &probes)
        };
        match probed {
            None => break,
            Some(None) => {}
            Some(Some(price)) => priced.push(AwakenPrice { price, ..key }),
        }
    }
    priced
}

/// R5247000, R923001: a fresh `AI_TRIGGER_PROBE_UNIT` spawned for `side` onto `state`, a sandbox, in the
/// zone a summon would take (`first_entry_zone`), by `seat`'s tool (one node, `sandbox_step`), and the id
/// of the card standing there. `None` when the counter is spent; `Some(None)` on a full unit row or a
/// refused spawn.
fn spawn_probe_unit(
    state: &GameState,
    seat: PlayerId,
    side: PlayerId,
    counter: &dyn NodeCounter,
) -> Option<Option<(GameState, String)>> {
    let Some(slot) = first_entry_zone(state, side, Row::Units) else {
        return Some(None);
    };
    let spawn = SandboxOp::Spawn {
        player: side,
        def_id: AI_TRIGGER_PROBE_UNIT.to_string(),
        radiant: None,
        to: SpawnZone::Field {
            row: slot.row,
            lane: slot.lane,
        },
    };
    let Some(placed) = sandbox_step(state, seat, spawn, counter)? else {
        return Some(None);
    };
    let Some(id) = card_at(&placed, slot).map(|card| card.id.clone()) else {
        return Some(None);
    };
    Some(Some((placed, id)))
}

/// R5247000, R70: a fresh `def_id` cast by `player`, Vanilla when `vanilla`, as an effect casts a new card
/// (`cast_new`): a cast is a play, so its `cardPlayed` and its `cardResolved` reach every trigger.
fn cast_probe(sink: &mut EngineSink<'_>, player: PlayerId, def_id: &str, vanilla: bool) {
    let mut card = new_instance(&mut *sink.state, def_id, player, Zone::Resolving { player });
    card.vanilla = vanilla;
    cast_card(sink, &card, CastOptions::default());
}

/// R5247000: `AI_TRIGGER_PROBE_DAMAGE` dealt to the unit `instance_id` with no source, as §4.4 deals a hit.
fn hit_unit(sink: &mut EngineSink<'_>, instance_id: &str) {
    let Some(target) = find_instance(sink.state, instance_id).cloned() else {
        return;
    };
    deal_damage(
        sink,
        DamageArgs {
            source: None,
            target: DamageTarget::Unit { instance: target },
            amount: AI_TRIGGER_PROBE_DAMAGE,
            flags: None,
        },
    );
}

/// R5247000: `state`, a sandbox (R923000), after the event `staged` for `unit`: a probe Unit summoned on
/// its side (`spawn_probe_unit`), the probe Unit `victim` destroyed by `seat`'s tool (R923003), a probe
/// Unit or a Vanilla probe Spell cast by its controller's opponent (`cast_probe`), or a hit on `unit`
/// itself (`hit_unit`), with what it queued drained. One node of `counter`, and those its events cost past it
/// (R4595003: `simulate`'s for a tool, `settled_charged`'s for a cast or a hit): `None` when the counter
/// refuses it; `Some(None)` when the event is not staged (no room, no victim, a refused tool) or the step
/// panics, leaves a prompt open or ends the game.
fn stage_event(
    state: &GameState,
    seat: PlayerId,
    unit: &CardInstance,
    staged: Staged,
    victim: Option<&str>,
    counter: &dyn NodeCounter,
) -> Option<Option<GameState>> {
    let side = staged.side(unit.controller);
    match staged {
        Staged::SummonedOwn | Staged::SummonedEnemy => {
            Some(spawn_probe_unit(state, seat, side, counter)?.map(|(placed, _)| placed))
        }
        Staged::DestroyedOwn | Staged::DestroyedEnemy => match victim {
            Some(instance_id) => {
                let destroy = SandboxOp::Destroy {
                    instance_id: instance_id.to_string(),
                };
                sandbox_step(state, seat, destroy, counter)
            }
            None => Some(None),
        },
        Staged::PlayedUnit => settled_charged(state, counter, |sink| {
            cast_probe(sink, side, AI_TRIGGER_PROBE_UNIT, false);
        }),
        Staged::PlayedSpell => settled_charged(state, counter, |sink| {
            cast_probe(sink, side, AI_TRIGGER_PROBE_SPELL, true);
        }),
        Staged::Hit => settled_charged(state, counter, |sink| hit_unit(sink, &unit.id)),
    }
}

/// R5247000: what the event `staged` on `before`, a sandbox (R923000), gives `unit`'s controller through
/// its text: the controller's evaluation after the event less after the same event beside its hookless
/// twin (`hookless_twin`, its text given back before it is scored, `with_text_back`), plus
/// `AI_EVAL.next_turn_mana` per crystal gained over the twin (`gain_over`). A death's victim is spawned
/// first, on the base both share, so what answers its arrival cancels; a hit that would kill the unit is
/// not staged, since the twin's death would price its Death. Signed: a costly trigger is a debt. Two nodes,
/// three for a death; `None` when the counter is spent, `Some(None)` when either side's event is not staged
/// (`stage_event`).
fn staged_price(
    before: &GameState,
    seat: PlayerId,
    unit: &CardInstance,
    staged: Staged,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let spawned;
    let (base, victim) = match staged {
        Staged::DestroyedOwn | Staged::DestroyedEnemy => {
            let side = staged.side(unit.controller);
            let Some((placed, victim)) = spawn_probe_unit(before, seat, side, counter)? else {
                return Some(None);
            };
            spawned = placed;
            (&spawned, Some(victim))
        }
        Staged::Hit if unit_view(before, unit).health <= AI_TRIGGER_PROBE_DAMAGE => return Some(None),
        _ => (before, None),
    };
    let Some(unit) = find_instance(base, &unit.id).cloned() else {
        return Some(None);
    };
    let Some(hooked) = stage_event(base, seat, &unit, staged, victim.as_deref(), counter)? else {
        return Some(None);
    };
    let (twin, granted) = hookless_twin(base, &unit);
    let Some(plain) = stage_event(&twin, seat, &unit, staged, victim.as_deref(), counter)? else {
        return Some(None);
    };
    let plain = with_text_back(plain, &unit, &granted);
    Some(Some(gain_over(&hooked, &plain, unit.controller)))
}

/// R5247000: what the events `unit`'s text answers give its controller on `before`, a sandbox (R923000):
/// one of each event the root stages that its triggers name (`staged_events_of`), each priced on `before`
/// alone (`staged_price`), summed. `None` when the counter is spent; `Some(None)` when no event is priced.
fn trigger_probe(
    before: &GameState,
    seat: PlayerId,
    unit: &CardInstance,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let mut total: Option<f64> = None;
    for staged in staged_events_of(before, unit) {
        if let Some(price) = staged_price(before, seat, unit, staged, counter)? {
            total = Some(total.unwrap_or(0.0) + price);
        }
    }
    Some(total)
}

/// R5247000, R923001: `trigger_probe` for `card`, a Unit in `seat`'s hand, placed on its field first
/// (`spawn_hand_unit`). One that enters Dormant answers nothing (`script_of` runs none of its text).
fn spawned_trigger_probe(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let Some((placed, unit)) = spawn_hand_unit(world, seat, card, counter)? else {
        return Some(None);
    };
    trigger_probe(&placed, seat, &unit, counter)
}

/// R5247000: the trigger prices a decision of `seat`'s passes (`Prices`), probed on `world`, its probe
/// world (R185), each card once: every unit acting on the seat's field whose text answers an event the
/// root stages (`has_staged_trigger`), then every one on the enemy's, whose face is public, each as its
/// controller's, then each Unit in the seat's own hand with one, placed first (R923001). It never reads the
/// enemy's hand, and `active_units_of` lists no face-down card and no Dormant one. Each staged event is
/// priced against the same event beside the unit's hookless twin (`trigger_probe`). On a sandbox copy
/// (R923000), automatic turn end off (R345), no price passed, at most `AI_TRIGGER_PROBE_NODES` nodes from
/// `counter`, each a real engine step whose own trigger chain the engine's cap cuts and the node pays for
/// (R4595003), and none when no card answers a staged event.
pub fn trigger_prices(world: &GameState, seat: PlayerId, counter: &dyn NodeCounter) -> Vec<TriggerPrice> {
    if AI_EVAL.trigger == 0.0 || world.pending.is_some() || world.result.is_some() {
        return Vec::new();
    }
    let field = active_units_of(world, seat)
        .into_iter()
        .chain(active_units_of(world, seat.opponent()))
        .map(|unit| (unit, false));
    let hand = world.players[seat]
        .hand
        .iter()
        .filter(|card| card_type_of_face(world, &card.def_id, card.radiant) == CardType::Unit)
        .map(|card| (card, true));
    let mut candidates: Vec<(TriggerPrice, &CardInstance, bool)> = Vec::new();
    for (card, in_hand) in field.chain(hand) {
        if has_staged_trigger(world, card) && !candidates.iter().any(|(key, _, _)| key.is_for(card)) {
            candidates.push((TriggerPrice::key(card), card, in_hand));
        }
    }
    if candidates.is_empty() {
        return Vec::new();
    }
    let sandbox = sandbox_copy(world);
    let probes = create_sub_counter(counter, AI_TRIGGER_PROBE_NODES);
    let mut priced = Vec::new();
    for (key, card, in_hand) in candidates {
        let probed = if in_hand {
            spawned_trigger_probe(&sandbox, seat, card, &probes)
        } else {
            trigger_probe(&sandbox, seat, card, &probes)
        };
        match probed {
            None => break,
            Some(None) => {}
            Some(Some(price)) => priced.push(TriggerPrice { price, ..key }),
        }
    }
    priced
}

/// R4648000: whether `card`'s own turn or attack text evolves it (S #91 the Propagation's Wasp, S+ #161
/// Space Invader, S+ #T-AI-5 Lantern Distiller): its face prints no "Evolves when" and no trigger but a
/// turn or an attack hook. Those prices (`turn_hook_prices`, `attack_hook_prices`) already fire the hook
/// that evolves it, so the evolution probe leaves it to them.
fn own_hook_evolves(state: &GameState, card: &CardInstance) -> bool {
    let script = script_of(state, card);
    script.evolves_when.is_none()
        && script.triggers.is_empty()
        && (has_turn_hook(state, card) || has_attack_hook(state, card))
}

/// R3536001: whether the "Evolves when" condition `when` holds for `card` on `state`.
fn holds(when: &HasHook, state: &GameState, card: &CardInstance) -> bool {
    when(HookArgs {
        state,
        self_: card,
        radiant: card.radiant,
    })
}

/// R4648000: the road `card` stands on toward evolving, read for `seat` on throwaway copies of `state`
/// that are never settled nor kept: `ZonesFull` when its "Evolves when" holds once every empty unit zone
/// of its side holds a Vanilla copy of it, `FreeCards(n)` when it holds once `seat`'s own hand gains
/// enough (0) Cost Vanilla copies (n the free cards it then holds; never for an enemy card, whose hand the
/// seat cannot see), `Damage` when it holds once the card itself is left on `PROBE_HEALTH`, and `Event`
/// for a card with no "Evolves when", one whose condition already holds (something holds its text off),
/// and every other road.
fn evolve_condition(state: &GameState, seat: PlayerId, card: &CardInstance) -> EvolveCondition {
    let script = script_of(state, card);
    let Some(when) = script.evolves_when.as_ref() else {
        return EvolveCondition::Event;
    };
    if holds(when, state, card) {
        return EvolveCondition::Event;
    }
    let owner = card.controller;
    let mut full = state.clone();
    for (index, slot) in slots_of(owner, Row::Units).into_iter().enumerate() {
        if !jackioh_engine::is_empty(state, slot) {
            continue;
        }
        let mut filler = card.clone();
        filler.id = format!("{}-evolve-zone-{}", card.id, slot.lane);
        filler.zone = Zone::Field {
            player: slot.player,
            row: slot.row,
            lane: slot.lane,
        };
        filler.vanilla = true;
        if let Some(zone) = full.players[owner].units.get_mut(index) {
            *zone = Some(vec![filler]);
        }
    }
    if holds(when, &full, card) {
        return EvolveCondition::ZonesFull;
    }
    if owner == seat {
        let mut more = state.clone();
        for added in 1..=HAND_CAP_MAX {
            let mut filler = card.clone();
            filler.id = format!("{}-evolve-free-{added}", card.id);
            filler.zone = Zone::Hand { player: owner };
            filler.cost_override = Some(FREE_COST);
            filler.cost_mod = 0;
            filler.vanilla = true;
            more.players[owner].hand.push(filler);
            if holds(when, &more, card) {
                return EvolveCondition::FreeCards(free_cards_held(state, owner).saturating_add(added));
            }
        }
    }
    let view = unit_view(state, card);
    let mut hurt = card.clone();
    hurt.damage += view.health - PROBE_HEALTH;
    if holds(when, state, &hurt) {
        return EvolveCondition::Damage;
    }
    EvolveCondition::Event
}

/// R4648000, R1849001: `before` after its card `instance_id` evolves (`evolve_now`: its Evolve text's
/// first run inline, the evolution multiplier's extra runs queued) and `settled_after` drains it. One node
/// of `counter`: `None` when the counter refuses it; `Some(None)` when the evolution panics
/// (`note_sim_panic`), or leaves a prompt open or the game over, which the probe neither answers nor
/// prices.
fn evolve_once(
    before: &GameState,
    instance_id: &str,
    counter: &dyn NodeCounter,
) -> Option<Option<GameState>> {
    settled_once(before, counter, |sink| {
        if let Some(card) = find_instance(sink.state, instance_id).cloned() {
            evolve_now(sink, &card);
        }
    })
}

/// R4648000: what one run of `unit`'s Evolve text on `before`, a sandbox (R923000), gives its controller,
/// and the road it stands on there (`evolve_condition`, read for `seat`): the controller's evaluation after
/// it evolves less before it, plus `AI_EVAL.next_turn_mana` per crystal it gained, which the evaluation
/// does not count, split evenly over the runs its text took (1 + the evolution multiplier's extra runs,
/// R3536003). Signed: a costly evolution is a debt. One node; `None` when the counter is spent,
/// `Some(None)` when the evolution is not priced (`evolve_once`).
fn evolve_probe(
    before: &GameState,
    seat: PlayerId,
    unit: &CardInstance,
    counter: &dyn NodeCounter,
) -> Option<Option<(f64, EvolveCondition)>> {
    let Some(after) = evolve_once(before, &unit.id, counter)? else {
        return Some(None);
    };
    let owner = unit.controller;
    let runs = 1 + extra_runs(before, owner, Multiplied::Evolutions).max(0);
    let gain = gain_over(&after, before, owner);
    Some(Some((
        gain / f64::from(runs),
        evolve_condition(before, seat, unit),
    )))
}

/// R4648000, R923001: `evolve_probe` for `card`, a Unit in `seat`'s hand, placed on its field first
/// (`spawn_hand_unit`). One that cannot evolve once placed (one that filled the row evolved as it entered)
/// prices nothing.
fn spawned_evolve_probe(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    counter: &dyn NodeCounter,
) -> Option<Option<(f64, EvolveCondition)>> {
    let Some((placed, unit)) = spawn_hand_unit(world, seat, card, counter)? else {
        return Some(None);
    };
    if !can_evolve(&placed, &unit) {
        return Some(None);
    }
    evolve_probe(&placed, seat, &unit, counter)
}

/// R4648000: the evolution prices a decision of `seat`'s passes (`Prices`), probed on `world`, its probe
/// world (R185), each card once: every unit acting on the seat's field that can still evolve
/// (`can_evolve`), then every one on the enemy's, whose face and evolved mark are public, each as its
/// controller's, then each Unit in the seat's own hand that can, placed first (R923001). It never reads the
/// enemy's hand, and it leaves a card its own turn or attack text evolves to those prices
/// (`own_hook_evolves`). Each evolution is priced against the state before it (`evolve_probe`). On a
/// sandbox copy (R923000), automatic turn end off (R345), no price passed, at most
/// `AI_EVOLVE_PROBE_NODES` nodes from `counter`, and none when no card can evolve.
pub fn evolve_prices(world: &GameState, seat: PlayerId, counter: &dyn NodeCounter) -> Vec<EvolvePrice> {
    if AI_EVAL.evolve == 0.0 || world.pending.is_some() || world.result.is_some() {
        return Vec::new();
    }
    let field = active_units_of(world, seat)
        .into_iter()
        .chain(active_units_of(world, seat.opponent()))
        .map(|unit| (unit, false));
    let hand = world.players[seat]
        .hand
        .iter()
        .filter(|card| card_type_of_face(world, &card.def_id, card.radiant) == CardType::Unit)
        .map(|card| (card, true));
    let mut candidates: Vec<(EvolvePrice, &CardInstance, bool)> = Vec::new();
    for (card, in_hand) in field.chain(hand) {
        if can_evolve(world, card)
            && !own_hook_evolves(world, card)
            && !candidates.iter().any(|(key, _, _)| key.is_for(card))
        {
            candidates.push((EvolvePrice::key(card), card, in_hand));
        }
    }
    if candidates.is_empty() {
        return Vec::new();
    }
    let sandbox = sandbox_copy(world);
    let probes = create_sub_counter(counter, AI_EVOLVE_PROBE_NODES);
    let mut priced = Vec::new();
    for (key, card, in_hand) in candidates {
        let probed = if in_hand {
            spawned_evolve_probe(&sandbox, seat, card, &probes)
        } else {
            evolve_probe(&sandbox, seat, card, &probes)
        };
        match probed {
            None => break,
            Some(None) => {}
            Some(Some((price, condition))) => priced.push(EvolvePrice {
                price,
                condition,
                ..key
            }),
        }
    }
    priced
}

/// Who swings next, for the threat and pressure terms: "enemy" (the default) reads a state as the end
/// of `seat`'s turn, where the enemy's board attacks before `seat` can answer; "seat" reads it as the
/// start of `seat`'s turn (the opponent's reply has been played out), where `seat` attacks first and
/// the enemy's board is a threat `seat` still has a whole turn to answer.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
#[serde(rename_all = "camelCase")]
pub enum NextSwing {
    #[default]
    Enemy,
    Seat,
}

/// `evaluate_priced` with no price (`Prices::NONE`): the evaluation outside a decision.
pub fn evaluate(state: &GameState, seat: PlayerId, next: NextSwing, w: &EvalWeights) -> f64 {
    evaluate_priced(state, seat, next, w, Prices::NONE)
}

/// A score for `seat` (higher is better). Pure, cheap (O(cards)), reads only public-or-sampled state.
/// `w` is the AI's own AI_EVAL unless a caller brings its own weights (the greedy baseline's
/// GREEDY_EVAL, which tuning the AI never moves); `prices` are the decision's (R2424000, R2477000,
/// R2564000, R2688000, R3064000).
pub fn evaluate_priced(
    state: &GameState,
    seat: PlayerId,
    next: NextSwing,
    w: &EvalWeights,
    prices: &Prices,
) -> f64 {
    let opp = seat.opponent();
    if let Some(result) = &state.result {
        let turn = f64::from(state.turn);
        // R1843004: the game as it ended for this seat, so the opponent's flight is a draw here.
        return match outcome_for(result, seat) {
            SeatOutcome::Win => w.win - turn,
            SeatOutcome::Loss => -w.win + turn,
            SeatOutcome::Draw => w.drawn,
        };
    }

    let seat_first = next == NextSwing::Seat;
    // R3793000: the player on turn still swings this turn when it is the one `next` says swings first.
    let on_turn_swings = (state.active == seat) == seat_first;
    let enemy_damage = face_threat_from(state, opp, w, on_turn_swings);
    let our_damage = face_threat_from(state, seat, w, on_turn_swings);
    // §13.4, R964000: a hero's life is `effective_life`, own HP and the team's pool in a Duos duel,
    // the hero's health in a 1v1 game.
    let seat_life = effective_life(state, seat);
    let opp_life = effective_life(state, opp);
    let threat_share = if seat_first { w.answerable_threat } else { 1.0 };
    // R4188000: the threat is judged against that life less what the teammate's duel is about to take
    // off the pool.
    let threat_life = seat_life - prices.pool_loss_of(seat);
    let threat = threat_share
        * (if enemy_damage >= threat_life {
            w.lethal_threat
        } else {
            w.threat_per_damage * f64::from(enemy_damage)
        });
    let pressure = if our_damage >= opp_life {
        if seat_first {
            w.lethal_on_board
        } else {
            w.lethal_pressure
        }
    } else {
        w.pressure_per_damage * f64::from(our_damage)
    };

    // §2.5: the game is a draw at the turn cap, which scores nothing, so late on every point of damage
    // on the enemy hero is worth more than the concave hero value alone says.
    let span = (f64::from(TURN_CAP_PLAYER_TURNS) - w.closing_from).max(1.0);
    let progress = ((f64::from(state.turn) - w.closing_from).max(0.0) / span).min(1.0);
    let closing = w.closing_weight * progress * f64::from(starting_life(state, opp) - opp_life);

    // R3822000: the life each hero's coming Burn and Toxic take; the enemy's counts at the race's rate too.
    let seat_ticks = coming_hero_ticks(state, seat, w);
    let opp_ticks = coming_hero_ticks(state, opp, w);
    let race = w.enemy_health * (f64::from(opp_life) - w.hero_affliction * f64::from(opp_ticks));

    let board = material(state, seat, seat, w, prices) - material(state, opp, seat, w, prices);

    hero_side(state, seat, seat_ticks, w) - hero_side(state, opp, opp_ticks, w) + board - threat
        + pressure
        + closing
        - race
}
