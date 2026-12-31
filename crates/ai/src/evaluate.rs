//! The AI's static evaluation (SPEC §9.9): hero health (concave), armor, board stats and keywords through
//! §10.4's layers, hand, library, each side's face damage next turn against the other's life (a Duos duel's
//! own HP and team pool, R964000) and, late, the turn cap; plus banked public state, coming refreshes, Stack
//! piles' dormant cards, Windfury's second attack and graveyard plays. The decision's root probes the
//! `Prices` the rest read: Deaths, turn hooks, Activates, attack hooks, wake triggers, evolutions and
//! event-answering text. Also: `float_credit`, Burn and Toxic (R3822000), Feng Shui (R3951100), dead
//! Tradable cards (R4154400), Spice's Credits (R4440002) and Living Bomb (R4154402). It reads only what the
//! seat may know or a determinization sampled, never a difficulty, and of a handicap only the turn draws a
//! deck running out is read by (R180, R9738000).

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use indexmap::{IndexMap, IndexSet};
use jackioh_engine::Feature;
use jackioh_engine::afflictions::{Affliction, Riders};
use jackioh_engine::bind::bound_turns;
use jackioh_engine::casts_on_draw;
use jackioh_engine::catalog::identity_of;
use jackioh_engine::config::{
    BRITTLE_TICK, CALL_TO_CHAOS_RADIANT_EFFECTS, DRAW_EVERY_TURN, DRAWS_PER_TURN, DUOS_OWN_HEALTH,
    DURABILITY_SPENT_OUT, FATIGUE_DAMAGE, FIRST_GRADE, HAND_CAP_MAX, HERO_HEALTH, JADE_ASCEND_AT,
    JADE_BEAUTY_AT, JLARDS_HERO_HEALTH, MAX_MANA, TUNE_HARMFUL_KEYWORDS, TUNE_STAT_TOTAL,
    TURN_CAP_PLAYER_TURNS, UNIT_ZONES,
};
use jackioh_engine::damage_rules::friendly_damage_taker;
use jackioh_engine::discard_cast::casts_on_discard;
use jackioh_engine::effects::NO_HERO_ATTACK_TURN_KEY;
use jackioh_engine::effects::turn_buff::{timed_buffs_of, turn_buff_of};
use jackioh_engine::effects::{
    ALLURE_MARK, DELAYED_DESTROY_HOOK, DELAYED_DISCARD_HAND_HOOK, DELAYED_KILL_DEADLINE_HOOK,
};
use jackioh_engine::evolution::{can_evolve, evolve_now};
use jackioh_engine::float::float_cuts_in_hand;
use jackioh_engine::geometry::is_void;
use jackioh_engine::grants::has_end_of_turn_grant;
use jackioh_engine::multipliers::{Multiplied, extra_runs};
use jackioh_engine::revealed_hand::hand_card_revealed_to;
use jackioh_engine::script::{InsteadRedirect, ReplacementMoment, ReplacementWhere, StaticFlags};
use jackioh_engine::scripts::face_ref;
use jackioh_engine::state::{GrantOn, KnownAs};
use jackioh_engine::zones::BOTH_ROWS;
use jackioh_engine::{
    ActionBody, AltWinCondition, AttackHealth, AttackTarget, AuraTable, CardDef, CardInstance, CardType,
    CastOptions, CostOptions, DamageArgs, DamageTarget, EngineSink, FengShuiOutcome, GameEvent,
    GameEventType, GameState, Grant, HasHook, HeroHitSteps, HookArgs, HookKind, HookName, Keyword,
    KeywordKind, ModifierExpiry, ModifierKind, NumberedKey, PERCENT, PLAYER_IDS, ParamBetter,
    ParamValueOptions, Phase, PlayerId, PlayerModifier, PlayerState, Position, Resume, ResumeOptions, Rng,
    Row, SandboxOp, SeatOutcome, SettleOptions, Slumber, SpawnZone, StrikeAim, Tag, TriggerHolder,
    TriggerZone, Tuning, TurnLog, UnitView, Zone, ZoneName, ZoneSlot, acting_in, acting_units_of,
    acting_with_flag, active_brittle_count, active_units_of, acts_to_awaken, aim_restriction_in,
    animated_with_stats, apply_sandbox, armor_of, attack_targets, attacks_per_turn_in, awaken_card,
    backrow_is_public, board_totals, brittle_due_by, burn_on, can_attack, cannot_attack, card_at,
    card_keywords, card_type_of_face, carried_out_of_combat, cast_card, converts_to, credit_lapsing,
    damage_pool_of, deal_damage, death_hook_of, declare_attack, declared_or, draw_limit_of, effective_cost,
    effective_life, exit_mark, face_of, fatigue_immune, find_def, find_instance, find_instance_mut,
    first_entry_zone, first_entry_zone_where, flags_of, freed_by_tribute, frozen_forever, frozen_next_turn,
    gauntlet_acts, giga, handicap_of, has_keyword, has_stat_line, heal_multiplier_of, hero_armor_of,
    hero_burn_of, hero_toxic_of, hull_def_of, ignores_taunt, immutable_by, in_hole, is_asleep,
    is_dormant_starship, is_extra_turn_card, is_face_down, is_giga, is_locked, is_open, is_sick, is_skirmish,
    is_slumbering, is_standing_unit, is_starship_piece, is_temporary_card, is_tradable, is_trap_type,
    lasting_text_dormant, lasting_text_off, left_field_after, legal_actions, lost_refreshes_left, luck_of,
    lucky_on, modifier_is_live, never_played, new_instance, outcome_for, override_of, owed_mana_of, own_cost,
    param_value, params_of, pays_credits_like_a_resource, pile_at, plague_on, playable_in_graveyard,
    printed_cost, query_cost, queue_hook, rear_units_of, rears_among, reborn_body_of, reset_instance,
    run_resume, script_of, scripts_for, settle, slots_of, slumber_turns_of, starship_pieces_of,
    start_slumber_on_field, stats_with_buffs, stays_sick, stolen_mana_crystals_of, subsystems,
    sums_across_sources, sync_fused_scripts, tags_of, takes_move, takes_strike_back_in, toxic_on,
    tribute_cost_of, trigger_holders_with_hook, unit_damage_cap, unit_has, unit_view, units_on_field_of,
    why_sandbox_refused, with_pool_hold, yard_at_turn_start,
};
use jackioh_engine::{card_type_of, contract_of, times_played_of};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::candidates::{Side, action_key, blow, cleaved_neighbours_in, side_of_view};
use crate::config::{
    AI_ACTIVATION_PROBE_NODES, AI_AFFLICTION_TICKS, AI_ALTERNATE_EFFECT, AI_ALTERNATE_EFFECT_START,
    AI_ATTACK_HOOK_PROBE_NODES, AI_AWAKEN_PROBE_NODES, AI_CHAIN_LAST_CARDS, AI_CLEAVE_BASE_SHARE,
    AI_CLEAVE_NEIGHBOUR_SHARE, AI_DEAL_CARD, AI_DEATH_PROBE_NODES, AI_DISENCHANT_WATCH_CREDIT_KEYS,
    AI_DISENCHANT_WATCH_DISENCHANTS, AI_ENTRENCH_LOCKED_KEY, AI_EVAL, AI_EVOLVE_PROBE_NODES,
    AI_FILLED_LOCK_SHARE, AI_FRAGILE_KEPT_HEALTH, AI_HAND_ACTIVATION_PROBE_NODES, AI_HARMFUL_DRAWS,
    AI_HELD_EFFECT_CARDS, AI_HELD_EFFECT_FLAT_FIRINGS, AI_HELD_EFFECT_PROBE_NODES, AI_HELD_EFFECT_SAMPLES,
    AI_INFINITE_LUCK_POINTS, AI_INFINITE_MANA_MIN_FREED, AI_LANE_HOOK_PROBE_NODES, AI_LANE_HOOKS,
    AI_LANE_UNIT_HOOK_FIRINGS, AI_LANE_UNIT_HOOK_PROBE_NODES, AI_LANE_UNIT_HOOKS, AI_LIFT_STEP,
    AI_LIFT_ZONES_KEY, AI_LOCKED_PLAYS, AI_PIECE_GRANT_PROBE_NODES, AI_PLAGUE_BOMBS,
    AI_PLAY_TRIGGER_PROBE_NODES, AI_PROMPT_ACTIVATION_PROBE_NODES, AI_QUEST_PROBE_NODES, AI_SEARCH,
    AI_STANDING_FACE_DOWN_TURNS, AI_STAY_FIRING_PROBE_NODES, AI_STAY_FIRING_PROBES, AI_STAY_FIRING_REPEAT,
    AI_SUMMON_WATCH_STATS_KEY, AI_TAXED_PLAYS, AI_TRADED_BY_FIELD_CARDS, AI_TRADED_CLEAR_DISCARD_CASTS,
    AI_TRADED_CLEAR_SMALL_HAND, AI_TRADED_CLEARS, AI_TRAP_PROBE_ANSWERS, AI_TRAP_PROBE_ENEMY_UNIT_PLAYS,
    AI_TRAP_PROBE_NODES, AI_TRIGGER_PROBE_DAMAGE, AI_TRIGGER_PROBE_NODES, AI_TRIGGER_PROBE_SPELL,
    AI_TRIGGER_PROBE_UNIT, AI_TURN_HOOK_PROBE_ANSWERS, AI_TURN_HOOK_PROBE_NODES, AI_UNPRICED_HELD_EFFECTS,
    AI_YARD_LAUNCH_PROBE_NODES, AI_YARD_PROBES, EvalWeights, trace_cost,
};
use crate::config::{AI_BOUND_TURN_DISCOUNT, AI_TRAP_PROBE_OWN_PLAYS};
use crate::crits::{crit_expected_share, crit_odds_in, crit_strike_in, printed_crit_odds, strike_pierces_in};
use crate::observe::{HIDDEN_DEF_ID, INSTANCE_ID_PREFIX, number_after};
use crate::price_auras::price_rules_worth;
use crate::reply::{Known, answered_activation, hidden_card_ids};
use crate::simulate::{
    AnswersTried, best_auto_answer, create_sub_counter, events_surcharge, note_sim_panic, probe_fires_start,
    simulate,
};
use crate::types::NodeCounter;

/// The life `player` started with, which anchors the hero value and `closing` (R964000): HERO_HEALTH in 1v1;
/// in Jlore Jlards JLARDS_HERO_HEALTH; in a Duos duel own HP (DUOS_OWN_HEALTH, §13.7) plus the team pool at
/// its cap (§13.4). Public (§13.6).
pub fn starting_life(state: &GameState, player: PlayerId) -> i32 {
    match state.players[player].duos {
        Some(life) => DUOS_OWN_HEALTH + life.pool_cap,
        None if state.jlards.is_some() => JLARDS_HERO_HEALTH,
        None => HERO_HEALTH,
    }
}

/// Concave value of a hero's life (`effective_life`, R964000): heroHealth × sqrt(h × start), `start` its
/// `starting_life`, so a full hero is worth its life (30 in 1v1).
fn hero_value(health: i32, start: i32, w: &EvalWeights) -> f64 {
    if health <= 0 {
        return -w.win;
    }
    w.hero_health * (f64::from(health) * f64::from(start)).sqrt()
}

/// §4.4 step 8: healing `player`'s hero by `amount` on `hero_value`'s curve, its healing multiplier included
/// (R1180003). A hero's heal has no cap (§6.3).
pub(crate) fn heal_worth(state: &GameState, player: PlayerId, amount: i32, w: &EvalWeights) -> f64 {
    let life = effective_life(state, player);
    if amount <= 0 || life <= 0 {
        return 0.0;
    }
    let start = starting_life(state, player);
    let healed = amount.saturating_mul(heal_multiplier_of(state, player));
    hero_value(life.saturating_add(healed), start, w) - hero_value(life, start, w)
}

/// E8, R413: whether a heal of `player`'s hero becomes Pierce damage (`replacements::healing_replaced`,
/// read-only): another player's `HealToDamage` modifier (R169) or face-up `heal_to_damage` card (a face-down
/// one is unmodeled, R33/R1487000).
pub(crate) fn heal_converted(state: &GameState, player: PlayerId) -> bool {
    PLAYER_IDS
        .into_iter()
        .filter(|other| *other != player)
        .any(|other| {
            state.players[other].mods.iter().any(|modifier| {
                matches!(modifier.kind, ModifierKind::HealToDamage { .. })
                    && modifier_is_live(state, modifier)
            }) || acting_with_flag(state, other, Feature::heal_to_damage, |flags| {
                flags.heal_to_damage
            })
        })
}

/// §10.8, R33, R686: whether `seat` may read this backrow card (`backrow_is_public`, as `view_for`). A
/// placeholder never may, asked first since the rule reads the definition.
fn readable_by(state: &GameState, card: &CardInstance, seat: PlayerId) -> bool {
    find_def(Some(state), &card.def_id).is_some() && backrow_is_public(state, card, seat)
}

/// R8571000: what a backrow card `seat` cannot read adds for the turns of the seat's it has stood:
/// `w.standing_face_down` per crystal of the cost it shows (R351, at least 1) for each turn of the seat's
/// begun since it was set, the first aside, at most `AI_STANDING_FACE_DOWN_TURNS`. Its stamp (`summonedTurn`,
/// the turn it was set) is public, and R185 keeps it. The count runs to the seat's latest turn, so
/// the other player's turn adds none.
pub(crate) fn standing_face_down(
    state: &GameState,
    card: &CardInstance,
    seat: PlayerId,
    w: &EvalWeights,
) -> f64 {
    if w.standing_face_down == 0.0 {
        return 0.0;
    }
    let Some(set_on) = card.summoned_turn else {
        return 0.0;
    };
    let latest = if state.active == seat {
        state.turn
    } else {
        state.turn - 1
    };
    let stood = ((latest - set_on).max(0) / 2).min(AI_STANDING_FACE_DOWN_TURNS);
    if stood == 0 {
        return 0.0;
    }
    // R351: the cost it shows: a placeholder's is the one `redact` parks on it, and R762 samples a world's
    // trap at it.
    let shown = if card.def_id == HIDDEN_DEF_ID {
        card.cost_override.unwrap_or(0)
    } else {
        effective_cost(state, card, CostOptions::default())
    }
    .max(1);
    w.standing_face_down * f64::from(shown) * f64::from(stood)
}

/// B3.3: the share of itself a card keeps under its Brittle count (`active_brittle_count`), 1 with none.
fn brittle_share(card: &CardInstance, w: &EvalWeights) -> f64 {
    match active_brittle_count(card) {
        None => 1.0,
        Some(count) => 1.0 - w.brittle_discount / f64::from(count.max(1)),
    }
}

/// R4154402: whether a Living Bomb (`AI_PLAGUE_BOMBS`) lies in either backrow: `plague_doomed`'s cheap test.
pub(crate) fn plague_bomb_on_field(state: &GameState) -> bool {
    PLAYER_IDS.into_iter().any(|player| {
        state.players[player]
            .backrow
            .iter()
            .flatten()
            .any(|card| AI_PLAGUE_BOMBS.contains(&identity_of(&card.def_id)))
    })
}

/// R4154402, R400: whether a Living Bomb destroys permanent `card` at its controller's next turn start: it
/// has a Plague Counter, is not Indestructible (R46), and an `AI_PLAGUE_BOMBS` card holds the hook firing
/// then: its controller's start-of-turn hook (base face) or the other side's start-of-the-opponent's-turn
/// hook (either face). Plague Counters (R471) and a face-up Bomb are public.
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
                    && AI_PLAGUE_BOMBS.contains(&identity_of(&holder.card.def_id))
            })
    };
    bomb_holds(HookName::StartOfTurn, card.controller)
        || bomb_holds(HookName::StartOfOpponentTurn, card.controller.opponent())
}

/// R4154402: a permanent a Living Bomb dooms (`plague_doomed`) keeps Brittle 1's share (`brittle_discount`),
/// a crumble coming at the same stage; 1 otherwise or at a zero `brittle_discount`.
fn plague_share(state: &GameState, card: &CardInstance, w: &EvalWeights) -> f64 {
    if w.brittle_discount == 0.0 || !plague_doomed(state, card) {
        return 1.0;
    }
    1.0 - w.brittle_discount
}

/// Whether the unit may attack at all: no "Can't attack", no E35 status bars it, not Frozen through its
/// controller's next turn (R1174000: one thawing at this turn's cleanup swings next turn), and, with
/// `w.kept_sick_read`, its own text does not keep it sick then without Rush or Charge (`kept_sick_bars`,
/// R5745000).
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

/// R845, §2.2: every turn start, an extra turn's too, numbers the next turn (`state.turn`). The player not on
/// turn starts at the next number; the player on turn at the one after.
const NEXT_START_TURNS: i32 = 1;
const OWN_NEXT_START_TURNS: i32 = 2;

/// R3793000: whether the unit's own Brittle tick destroys it before its controller's next attacks: its count
/// is at most `BRITTLE_TICK` (0 crumbles too), the tick is due at that controller's next start
/// (`brittle_due_by`), and it is not Indestructible (R46). With `on_turn_swings` the player on turn still
/// attacks this turn, its tick past. An extra turn owed to the player on turn starts as its turn ends (R846);
/// one owed to the other player only delays a tick, so is ignored.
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

/// R4065000: whether the first tick of the unit's own Burn and Toxic (`tick_damage`) kills it at its
/// controller's next turn start, before that turn's attacks, with no body back that may attack at once. Every
/// such start ticks Toxic (R3540001), a Burn only on the side on turn (R7203005); an Indestructible unit
/// takes none; `on_turn_swings` and pools as in `crumbles_before_swing` and `afflicted` (R4064000). An
/// unspent Reborn's body is back summoning sick (R83) after a Toxic kill, so out unless it has Charge (or
/// Rush, `at_hero` false); after a Burn kill it swings. A Fragile unit falls to a tick of 1+ (R5236010).
pub(crate) fn afflicted_before_swing(
    auras: &AuraTable<'_>,
    unit: &CardInstance,
    view: &UnitView,
    on_turn_swings: bool,
    at_hero: bool,
    w: &EvalWeights,
) -> bool {
    let state = auras.state();
    let burn = if burns_this_turn(state, unit) {
        burn_on(unit)
    } else {
        0
    };
    let toxic = toxic_on(unit);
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
    let (taken, _) = tick_damage(cap, burn, toxic, true, &mut shield, pool);
    if !tick_destroys(view, taken) {
        return false;
    }
    if !has_keyword(&view.keywords, KeywordKind::Reborn) {
        return true;
    }
    // R4154000: after a Burn kill at this turn's end the Reborn body is unsick next turn.
    let mut shield = shielded;
    let (burned, _) = tick_damage(cap, burn, 0, true, &mut shield, pool);
    if tick_destroys(view, burned) {
        return false;
    }
    let (_, body) = reborn_return_in(auras, unit, w);
    !(has_keyword(&body.keywords, KeywordKind::Charge)
        || (!at_hero && has_keyword(&body.keywords, KeywordKind::Rush)))
}

/// R1124, R4065001: with `w.exile_on_damage_read`, whether `unit`'s hit exiles the Unit it damages, as
/// `damage.rs`'s step 7 reads it (`exiles_on_damage`, Meditative #72 The Banisher).
pub(crate) fn exiles_what_it_damages(state: &GameState, unit: &CardInstance, w: &EvalWeights) -> bool {
    w.exile_on_damage_read && flags_of(state, unit).exiles_on_damage == Some(true)
}

/// R49: a Deft unit (through the layers) in Defense Position: it can switch to Attack and still attack.
pub(crate) fn deft_in_defense(view: &UnitView) -> bool {
    view.position == Position::Def && has_keyword(&view.keywords, KeywordKind::Deft)
}

/// R2424000, R2687000, R4024000: what a unit's or backrow card's Death leaves its controller, as the root
/// priced it (`death_prices`), keyed by definition, face, granted Deaths, stat override (Trigor's Death reads
/// its base stats) and controller; a copy that changes sides reads none until probed there.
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

/// R2424000, R2566000: whether `card`'s death leaves its controller something to price: a live Death (unit or
/// backrow, R2687000), or, as a face-up Starship Piece, the copy it fuses into its Starship (R1852000).
fn leaves_behind(state: &GameState, card: &CardInstance) -> bool {
    death_hook_of(state, card).is_some() || is_starship_piece(state, card)
}

/// R2424000, R2687000: `unit`'s Death price by `prices` while it `leaves_behind` something (R2566000): its exact
/// entry's, or, for a card changed since the root, `changed_death`'s (R9740000); 0 with none or a zero `death`
/// weight.
fn death_price(state: &GameState, unit: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    if w.death == 0.0 {
        return 0.0;
    }
    let price = prices
        .deaths
        .iter()
        .find(|entry| entry.is_for(unit))
        .map(|entry| entry.price)
        .or_else(|| {
            let root = prices.changed_from(state, unit)?;
            changed_death(state, unit, root, prices)
        });
    match price {
        Some(price) if leaves_behind(state, unit) => price,
        _ => 0.0,
    }
}

/// R9740000: the Death price of `card`, changed from `root`: made Radiant, or a Starship hull, its root entry's;
/// fused, the sum over its ingredients, since a fusion runs each one's Death (R77).
fn changed_death(
    state: &GameState,
    card: &CardInstance,
    root: &CardInstance,
    prices: &Prices,
) -> Option<f64> {
    if card.def_id == root.def_id || card.starship.is_some() {
        return kept_death(card, root, prices);
    }
    let mut kept = Some(root);
    Some(ingredient_deaths(
        state,
        card,
        prices,
        &card.def_id,
        card.radiant,
        &mut kept,
    ))
}

/// R9740000: the Death entry `card` read as `root`, by the grants and the controller it has now. A Fuse folds a
/// stat override into the fused face and clears it, so a fused card's is `root`'s.
fn kept_death(card: &CardInstance, root: &CardInstance, prices: &Prices) -> Option<f64> {
    let stats_override = if card.def_id == root.def_id {
        card.stats_override
    } else {
        root.stats_override
    };
    prices
        .deaths
        .iter()
        .find(|entry| {
            entry.def_id == root.def_id
                && entry.radiant == root.radiant
                && entry.stats_override == stats_override
                && entry.grants.as_slice() == card.grants.as_deref().unwrap_or_default()
                && entry.controller == card.controller
        })
        .map(|entry| entry.price)
}

/// R9740000: the Death prices of fusion `def_id`'s ingredients, summed for `card`: the first that is `kept`
/// (taken once found) reads its root entry; another with a Death reads its definition's plain entry, on the
/// face its text runs on or else the base one; one with neither is read through its own ingredients. A Piece
/// fused into a card that is none loses the keyword (R1852001), so its price as one never counts.
fn ingredient_deaths(
    state: &GameState,
    card: &CardInstance,
    prices: &Prices,
    def_id: &str,
    radiant: bool,
    kept: &mut Option<&CardInstance>,
) -> f64 {
    let plain = |part: &str, face: bool| {
        prices.deaths.iter().find(|entry| {
            entry.def_id == part
                && entry.radiant == face
                && entry.stats_override.is_none()
                && entry.grants.is_empty()
                && entry.controller == card.controller
        })
    };
    let mut sum = 0.0;
    for part in subsystems::fuse::fused_ingredient_specs(state, def_id).unwrap_or_default() {
        if kept.is_some_and(|root| root.def_id == part.def_id) {
            sum += kept
                .take()
                .and_then(|root| kept_death(card, root, prices))
                .unwrap_or(0.0);
            continue;
        }
        let face = radiant || part.radiant == Some(true);
        let entry = plain(&part.def_id, face).or_else(|| plain(&part.def_id, false));
        sum += match entry {
            Some(entry) if face_ref(state, &part.def_id, face).death.is_some() => entry.price,
            _ => ingredient_deaths(state, card, prices, &part.def_id, face, kept),
        };
    }
    sum
}

/// R5436000: `card`'s granted End of turn abilities (FvH #79 Post Human Aesthetist's, R5237006) in order,
/// telling a granted copy's `TurnHookPrice` from a bare one's; an iterator, so `TurnHookPrice::is_for`
/// allocates nothing.
fn end_of_turn_grants(card: &CardInstance) -> impl Iterator<Item = &Grant> {
    card.grants
        .iter()
        .flatten()
        .filter(|grant| grant.on == Some(GrantOn::EndOfTurn))
}

/// R2477000, R2565000, R2689000, R4024000, R5436000: one firing of a card's turn hooks as the root priced it
/// (`turn_hook_prices`), keyed by definition, face, controller (as `ActivationPrice`) and granted End of turn
/// abilities (a granted copy fires more).
#[derive(Clone, Debug, PartialEq)]
pub struct TurnHookPrice {
    pub def_id: String,
    pub radiant: bool,
    /// R5436000: the End of turn abilities the card held when it was priced (`end_of_turn_grants`).
    pub grants: Vec<Grant>,
    pub controller: PlayerId,
    pub price: f64,
    /// R2689000: one firing of its start-of-the-opponent's-turn hook, which no multiplier repeats (R821);
    /// `price` is its start- and end-of-turn hooks'.
    pub opponent_turn: f64,
    /// R7391001: a staying card's next firings after the first, each on the state the last left.
    pub later: Vec<f64>,
    /// R7391001: the turn and the player on turn where it was priced, to count the firings since.
    pub priced_on: (i32, PlayerId),
    /// R7981005, R10126000: for a card whose turn hook reads where it stands (`is_lane_hook`), the backrow lane
    /// it was priced in, so a copy in another lane reads none of it; `None` for every other card.
    pub lane: Option<i32>,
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
            later: Vec::new(),
            priced_on: (0, card.controller),
            lane: lane_hook_lane(card),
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

    fn radiant(&self) -> bool {
        self.radiant
    }

    fn same_but_face(&self, card: &CardInstance) -> bool {
        self.controller == card.controller
            && self.grants.iter().eq(end_of_turn_grants(card))
            && self.lane.is_none_or(|lane| lane_hook_lane(card) == Some(lane))
    }
}

/// R7981005, R10126000: whether `def_id` is a card whose turn hook reads where it stands: the backrow zones
/// beside it (`AI_LANE_HOOKS`) or the Units in its lane and beside it (`AI_LANE_UNIT_HOOKS`).
fn is_lane_hook(def_id: &str) -> bool {
    AI_LANE_HOOKS.contains(&identity_of(def_id)) || is_lane_unit_hook(def_id)
}

fn is_lane_unit_hook(def_id: &str) -> bool {
    AI_LANE_UNIT_HOOKS.contains(&identity_of(def_id))
}

/// R10126001: the turn-hook price hand card `card` reads in backrow `lane`, 0 where `prices` has none for it.
pub(crate) fn lane_hook_read(prices: &Prices, card: &CardInstance, lane: i32) -> f64 {
    prices
        .turn_hooks
        .iter()
        .find(|entry| {
            entry.lane == Some(lane)
                && entry.def_id == card.def_id
                && entry.radiant == card.radiant
                && entry.controller == card.controller
                && entry.grants.iter().eq(end_of_turn_grants(card))
        })
        // `+ 0.0`: a firing of -0 reads as an unpriced lane does.
        .map_or(0.0, |entry| entry.price + entry.opponent_turn + 0.0)
}

/// R7981005: the backrow lane `card` stands in when it is a lane-reading hook card (`is_lane_hook`) in a
/// backrow zone; `None` anywhere else and for every other card.
fn lane_hook_lane(card: &CardInstance) -> Option<i32> {
    match card.zone {
        Zone::Field {
            row: Row::Backrow,
            lane,
            ..
        } if is_lane_hook(&card.def_id) => Some(lane),
        _ => None,
    }
}

/// R5156000, R9740000: a root price keyed by a card's definition, which a Starship hull's fuse rewrites
/// (R3539004), its face, which an upgrade does, and the rest of its key (`same_but_face`).
trait HullKeyed {
    fn def_id(&self) -> &str;
    fn radiant(&self) -> bool;
    fn same_but_face(&self, card: &CardInstance) -> bool;

    fn same_but_def(&self, card: &CardInstance) -> bool {
        self.radiant() == card.radiant && self.same_but_face(card)
    }
}

/// R5156000: the entry of `entries` priced for `card`: its exact definition's first, then, for a Starship
/// hull holding fused pieces (R3539004) that none keys, the first whose definition maps to the same hull,
/// its other keys alike. So a shipyard whose piece fused in at a turn start the reply played still reads
/// its root's prices. A fusion reads an ingredient's entry (R7405001). A card changed since the root reads, after
/// its hull's, the entry it read there, then `part_entry`'s (R9740000); every other card its exact one or none.
fn priced_entry<'a, T: HullKeyed>(
    state: &GameState,
    prices: &Prices,
    entries: &'a [T],
    card: &CardInstance,
) -> Option<&'a T> {
    let exact = |entry: &&T| entry.def_id() == card.def_id && entry.same_but_def(card);
    if let Some(entry) = entries.iter().find(exact) {
        return Some(entry);
    }
    if card.starship.is_some()
        && let Some(entry) = hull_entry(state, entries, card)
    {
        return Some(entry);
    }
    let changed = prices.changed_from(state, card);
    if let Some(entry) = changed.and_then(|root| root_entry(entries, root, card)) {
        return Some(entry);
    }
    // R7405001: a card a use fused into reads its own ingredient's entry.
    if card.starship.is_none()
        && let Some(parts) = subsystems::fuse::fused_ingredients(state, &card.def_id)
    {
        let kept = entries
            .iter()
            .find(|entry| entry.same_but_def(card) && parts.iter().any(|part| part == entry.def_id()));
        if kept.is_some() {
            return kept;
        }
    }
    changed.and_then(|_| part_entry(state, entries, card))
}

/// R5156000: the first entry whose definition maps to Starship `card`'s hull, once a fused piece renamed it.
fn hull_entry<'a, T: HullKeyed>(state: &GameState, entries: &'a [T], card: &CardInstance) -> Option<&'a T> {
    let hull = hull_def_of(state, &card.def_id);
    if hull == card.def_id {
        return None;
    }
    entries
        .iter()
        .find(|entry| entry.same_but_def(card) && hull_def_of(state, entry.def_id()) == hull)
}

/// R9740000: the entry `card` read as `root`, every other part of its key read on `card` as it is now.
fn root_entry<'a, T: HullKeyed>(entries: &'a [T], root: &CardInstance, card: &CardInstance) -> Option<&'a T> {
    entries.iter().find(|entry| {
        entry.def_id() == root.def_id && entry.radiant() == root.radiant && entry.same_but_face(card)
    })
}

/// R9740000: the entry of the first of `card`'s ingredients, nested ones included, that has one on `card`'s
/// face or, for a Radiant card, on the base face.
fn part_entry<'a, T: HullKeyed>(state: &GameState, entries: &'a [T], card: &CardInstance) -> Option<&'a T> {
    let on_face = |part: &str, face: bool| {
        entries
            .iter()
            .find(|entry| entry.def_id() == part && entry.radiant() == face && entry.same_but_face(card))
    };
    nested_ingredients(state, &card.def_id)
        .iter()
        .find_map(|part| on_face(part, card.radiant).or_else(|| on_face(part, false)))
}

/// R9740000: `def_id`'s ingredients, each before its own; none for a definition no Fuse minted.
fn nested_ingredients(state: &GameState, def_id: &str) -> Vec<String> {
    let mut parts = Vec::new();
    for part in subsystems::fuse::fused_ingredients(state, def_id).unwrap_or_default() {
        let nested = nested_ingredients(state, &part);
        parts.push(part);
        parts.extend(nested);
    }
    parts
}

/// R9740000: the cards a decision of `seat`'s can change and read, as they stand on its probe world: each side's
/// units on the field, Dormant and carried ones too, its other backrow cards but a face-down enemy one (each
/// sampled world redefines it under one id, R185), and the seat's hand.
pub(crate) fn root_cards_of(world: &GameState, seat: PlayerId) -> Vec<CardInstance> {
    let mut cards: Vec<CardInstance> = Vec::new();
    for player in PLAYER_IDS {
        cards.extend(units_on_field_of(world, player).into_iter().cloned());
        let backrow = world.players[player].backrow.iter().flatten();
        cards.extend(
            backrow
                .filter(|card| readable_by(world, card, seat) && !is_standing_unit(world, card))
                .cloned(),
        );
    }
    cards.extend(world.players[seat].hand.iter().cloned());
    cards
}

/// R2424000, R2477000, R2564000, R2688000, R3064000, R4648000, R5247000: the root's probed prices, passed
/// from `decide` through the search to every scorer, with a Duos duel's coming pool loss (R4188000) and the
/// crystals infinite mana frees each side (R5413000).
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
    /// R7404000: what its controller's first play of a turn gives through each Field Spell answering a play,
    /// apart from `triggers`, which can key the same card (R7471000).
    pub play_triggers: Vec<TriggerPrice>,
    /// R7322000: what one reveal of each face-down Trap of the seat's gives it, its hand's set first.
    pub traps: Vec<TrapPrice>,
    /// R9126000: what each open quest's reward gives its card's controller.
    pub quests: Vec<QuestPrice>,
    /// R4188000: in a Duos duel, the deciding seat and what its teammate's enemy board will take off the pool
    /// next round (`duos_pool_loss`); None in 1v1.
    pub pool_loss: Option<(PlayerId, i32)>,
    /// R5413000: the crystals infinite mana frees each side (`infinite_mana_freed`), read once on the probe
    /// world so no line's plays move them. Empty outside a decision: `infinite_mana_worth` reads the state.
    pub infinite_freed: Vec<(PlayerId, f64)>,
    /// R7319000: `expected_turns_left` on the probe world; `None` outside a decision (one firing).
    pub stay_turns: Option<i32>,
    /// R9090000: what tells a card the searched line shuffled into the deciding seat's library from one
    /// already there; `None` outside a decision.
    pub created_since: Option<CreatedSince>,
    /// R9127000: what one firing of each rest-of-game effect gives its holder.
    pub held_effects: Vec<HeldEffectPrice>,
    /// R9740000: the cards the seat could read as the root held them (`root_cards_of`). Empty outside a decision.
    pub root_cards: Vec<CardInstance>,
    /// R10374000: what the root knows of Jlore Jlards; None in any other game and outside a decision.
    pub jlards: Option<crate::jlards::JlardsPrices>,
}

/// R9127000: the gain of one firing of a held effect (`held_effect_prices`), keyed by its holder, its card's
/// face and the hook and step it re-enters. Its `data` is no key: a line's copy counts other turns.
#[derive(Clone, Debug, PartialEq)]
pub struct HeldEffectPrice {
    pub holder: PlayerId,
    pub def_id: String,
    pub radiant: bool,
    pub hook: String,
    pub step: String,
    pub price: f64,
}

impl HeldEffectPrice {
    fn is_for(&self, holder: PlayerId, resume: &Resume) -> bool {
        self.holder == holder
            && self.def_id == resume.def_id
            && self.radiant == resume.radiant
            && self.hook == resume.hook
            && self.step == resume.step
    }
}

/// R9090000: a decision's root as `library_created_worth` reads it. It names the seat, as `pool_loss` does:
/// the opponent is scored with the same prices.
#[derive(Clone, Debug, PartialEq)]
pub struct CreatedSince {
    pub seat: PlayerId,
    /// The root's `next_id`: `redact` sets it past every id the state names (R4824000).
    pub next_id: u32,
    /// The draws expected: the root's `expected_turns_left`, each at `stay_turn_share` of the one before.
    pub draws: f64,
    /// What a draw gives already: the mean `hand_card_value` of the library cards the seat was shown.
    pub draw_worth: f64,
}

impl CreatedSince {
    /// `world` as the root of a decision of `seat`'s.
    pub fn root(world: &GameState, seat: PlayerId) -> Self {
        Self {
            seat,
            next_id: world.next_id,
            draws: discounted_turns(expected_turns_left(world), AI_EVAL.stay_turn_share),
            draw_worth: draw_worth(world, seat, &AI_EVAL),
        }
    }

    /// Whether library card `card` was made after the root and shown to its owner: Created (R943, so no
    /// Glitch reset's redealt deck), numbered from the root on, with a `knownAs` record (R312).
    fn holds(&self, card: &CardInstance) -> bool {
        card.created == Some(true)
            && card.known_as.is_some()
            && number_after(&card.id, INSTANCE_ID_PREFIX).is_some_and(|number| number >= self.next_id)
    }

    /// The new cards in the seat's library.
    fn cards<'a>(&'a self, state: &'a GameState) -> impl Iterator<Item = &'a CardInstance> {
        state.players[self.seat]
            .library
            .iter()
            .filter(|card| self.holds(card))
    }

    /// The new cards by definition and recorded face, sorted and counted, for the beam's signatures; `None`
    /// with none.
    pub(crate) fn signature(&self, state: &GameState) -> Option<String> {
        let mut counts: BTreeMap<(&str, bool), usize> = BTreeMap::new();
        for card in self.cards(state) {
            let radiant = card.known_as.as_ref().is_some_and(|known| known.radiant);
            *counts.entry((card.def_id.as_str(), radiant)).or_insert(0) += 1;
        }
        (!counts.is_empty()).then(|| format!("{counts:?}"))
    }
}

impl Prices {
    /// No price: for every call outside a decision (probes, baselines, tools).
    pub const NONE: &'static Prices = &Prices {
        deaths: Vec::new(),
        turn_hooks: Vec::new(),
        activations: Vec::new(),
        attack_hooks: Vec::new(),
        awakenings: Vec::new(),
        evolutions: Vec::new(),
        triggers: Vec::new(),
        play_triggers: Vec::new(),
        traps: Vec::new(),
        quests: Vec::new(),
        pool_loss: None,
        infinite_freed: Vec::new(),
        stay_turns: None,
        created_since: None,
        held_effects: Vec::new(),
        root_cards: Vec::new(),
        jlards: None,
    };

    /// R9740000: `card` as the root held it, when a line since made it Radiant or fused it (its root definition is
    /// among its ingredients) under the same controller; `None` for every other card.
    fn changed_from(&self, state: &GameState, card: &CardInstance) -> Option<&CardInstance> {
        let root = self.root_cards.iter().find(|root| root.id == card.id)?;
        let changed = if root.def_id == card.def_id {
            card.radiant && !root.radiant
        } else {
            nested_ingredients(state, &card.def_id).contains(&root.def_id)
        };
        (changed && root.controller == card.controller).then_some(root)
    }

    /// R9090000: `created_since` alone, for a probe that prices what a Death or a turn hook shuffles in: with
    /// `stay_turns` it would repeat firings too (R7319000).
    fn created_only(world: &GameState, seat: PlayerId) -> Self {
        Self {
            created_since: Some(CreatedSince::root(world, seat)),
            ..Self::default()
        }
    }

    /// R4188000: the pool's coming loss if `seat` is the seat it was read for, else 0 (the opponent is scored
    /// with the same prices: reply.rs `judged`, simulate.rs's answerer).
    pub fn pool_loss_of(&self, seat: PlayerId) -> i32 {
        match self.pool_loss {
            Some((owner, loss)) if owner == seat => loss,
            _ => 0,
        }
    }

    /// R5413000: the crystals infinite mana frees `player` as the root read them; None outside a decision.
    pub fn infinite_freed_of(&self, player: PlayerId) -> Option<f64> {
        self.infinite_freed
            .iter()
            .find(|(of, _)| *of == player)
            .map(|(_, freed)| *freed)
    }
}

/// R2477000, R2689000: whether `card`'s printed face has a start-of-turn, end-of-turn or
/// start-of-the-opponent's-turn hook; a granted End of turn is `runs_turn_hook`'s (R5436000).
fn has_turn_hook(state: &GameState, card: &CardInstance) -> bool {
    let script = script_of(state, card);
    script.start_of_turn.is_some() || script.end_of_turn.is_some() || script.start_of_opponent_turn.is_some()
}

/// R5436000: whether `card` runs a turn hook: printed (`has_turn_hook`) or a granted End of turn
/// (`has_end_of_turn_grant`), which the engine runs as the holder's own (`end_of_turn_hook_of`, R5237006).
fn runs_turn_hook(state: &GameState, card: &CardInstance) -> bool {
    has_turn_hook(state, card) || has_end_of_turn_grant(card)
}

/// R2477000, R2689000, R5436000: what `card`'s turn hooks give its controller, by `prices`, while it
/// `runs_turn_hook` (R5237006): the start- and end-of-turn firing once per run of its controller's turn (1 +
/// `extra_runs`, floored at 0 as `queue_hooks_in_trigger_order` does; Meditative #9 Joint Filing, R820,
/// R821), a granted End of turn's included; the start-of-the-opponent's-turn firing once (R821). 0 with no
/// entry or a zero `turn_hook` weight.
fn turn_hook_price(state: &GameState, card: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    if w.turn_hook == 0.0 {
        return 0.0;
    }
    let Some(entry) = priced_entry(state, prices, &prices.turn_hooks, card) else {
        return 0.0;
    };
    if !runs_turn_hook(state, card) {
        return 0.0;
    }
    let runs = 1 + extra_runs(state, card.controller, Multiplied::TurnHooks).max(0);
    entry.price * f64::from(runs) + entry.opponent_turn
}

/// R7319000: whether `card`'s running face is a Field Spell or a Field Trap, which stays on the field.
fn stays_on_field(state: &GameState, card: &CardInstance) -> bool {
    matches!(
        card_type_of_face(state, &card.def_id, card.radiant),
        CardType::FieldSpell | CardType::FieldTrap
    )
}

/// R7391001: a backrow card's turn hooks over its stay: the first firing, then each turn's chained one
/// (`TurnHookPrice::later`, its last past them) at `stay_turn_share` of the turn before.
fn stay_hook_value(state: &GameState, card: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    let first = turn_hook_price(state, card, w, prices);
    let entry = priced_entry(state, prices, &prices.turn_hooks, card);
    let (Some(entry), Some(turns)) = (entry, stay_turns_of(state, card, w, prices)) else {
        return first * stay_firings(state, card, w, prices);
    };
    if entry.later.is_empty() || !runs_turn_hook(state, card) {
        return first * stay_firings(state, card, w, prices);
    }
    let runs = f64::from(1 + extra_runs(state, card.controller, Multiplied::TurnHooks).max(0));
    let fired = fired_since(entry, state, card.controller);
    let firing = |k: usize| match k {
        0 => entry.price,
        _ => entry.later[(k - 1).min(entry.later.len() - 1)],
    };
    let mut total = 0.0;
    let mut weight = 1.0;
    for turn in 0..usize::try_from(turns).unwrap_or(0) {
        total += weight * (firing(fired + turn) * runs + entry.opponent_turn);
        weight *= w.stay_turn_share;
    }
    total
}

/// R7391001: the turns of `controller`'s that ended between the entry's pricing and `state`, each having
/// fired its end-of-turn hook once.
fn fired_since(entry: &TurnHookPrice, state: &GameState, controller: PlayerId) -> usize {
    let (turn, active) = entry.priced_on;
    (turn..state.turn)
        .filter(|t| (active == controller) == ((t - turn) % 2 == 0))
        .count()
}

/// R7319000: the turns a staying card counts its per-turn text over, the root's `stay_turns` capped by
/// Brittle; `None` where it counts one firing.
fn stay_turns_of(state: &GameState, card: &CardInstance, w: &EvalWeights, prices: &Prices) -> Option<i32> {
    let turns = prices.stay_turns?;
    if w.stay_turn_share == 0.0 || !stays_on_field(state, card) {
        return None;
    }
    Some(
        active_brittle_count(card)
            .map_or(turns, |count| turns.min(count))
            .max(1),
    )
}

/// R7319000: the firings a backrow card's per-turn text counts in `material`: one outside a decision, for a
/// card that does not stay and at a zero share; else one each turn of `stay_turns_of`.
fn stay_firings(state: &GameState, card: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    stay_turns_of(state, card, w, prices).map_or(1.0, |turns| discounted_turns(turns, w.stay_turn_share))
}

/// R9458000: the uses of a backrow card's Activate counted in `material`: `stay_firings`, but only on the
/// turns its cooldown lets it be used, each at that turn's own share, and no more than its Durability left.
fn stay_uses(state: &GameState, card: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    let Some(turns) = stay_turns_of(state, card, w, prices) else {
        return 1.0;
    };
    let spacing = 1 + activation_rest(state, card);
    let usable = (turns - 1) / spacing + 1;
    let uses = subsystems::durability_left(state, card).map_or(usable, |left| usable.min(left));
    discounted_turns(uses.max(1), w.stay_turn_share.powi(spacing))
}

/// R9458000: the turns `card`'s Activate sits out after each use (R1841000, R3550003): the shortest of its
/// abilities' cooldowns, so 0 while one of them has none.
fn activation_rest(state: &GameState, card: &CardInstance) -> i32 {
    subsystems::abilities_of(state, card)
        .iter()
        .map(|decl| subsystems::cooldown_sits_out(state, card, decl))
        .min()
        .unwrap_or(0)
}

/// R7319000: `turns` firings, each worth `share` of the one before.
fn discounted_turns(turns: i32, share: f64) -> f64 {
    if share >= 1.0 {
        return f64::from(turns);
    }
    (1.0 - share.powi(turns)) / (1.0 - share)
}

/// R7319000: the turns the game is expected to run on, at least one: the fewer of the turns each hero lasts
/// at the other board's `face_threat` and each player's half of the turns the cap leaves (§2.5).
pub fn expected_turns_left(state: &GameState) -> i32 {
    expected_turns_left_in(&AuraTable::with_units(state))
}

/// `expected_turns_left` through one evaluation's `AuraTable`.
fn expected_turns_left_in(auras: &AuraTable<'_>) -> i32 {
    let state = auras.state();
    let mut turns = (TURN_CAP_PLAYER_TURNS - state.turn).max(0) / 2;
    for player in PLAYER_IDS {
        let threat = face_threat_from(auras, player.opponent(), &AI_EVAL, false);
        if threat > 0 {
            let life = (effective_life(state, player) + hero_armor_of(state, player)).max(1);
            turns = turns.min((life + threat - 1) / threat);
        }
    }
    turns.max(1)
}

/// R2564000, R2603000: one use of a card's Activate as the root priced it (`activation_prices`), keyed by
/// definition, face, controller (each copy aims at a different board) and held power (R4197000).
#[derive(Clone, Debug, PartialEq)]
pub struct ActivationPrice {
    pub def_id: String,
    pub radiant: bool,
    pub controller: PlayerId,
    /// R4197000: the power held when priced (`memory.power`, R43), since #98 Heroic Power's Activate is its
    /// power's; `None` for every other card.
    pub power: Option<String>,
    pub price: f64,
}

impl ActivationPrice {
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

    fn radiant(&self) -> bool {
        self.radiant
    }

    fn same_but_face(&self, card: &CardInstance) -> bool {
        self.controller == card.controller && self.power.as_deref() == held_power(card)
    }
}

/// R4197000, R43: the power `card` holds, which only #98 Heroic Power writes; `None` for every other card.
fn held_power(card: &CardInstance) -> Option<&str> {
    card.memory
        .get(subsystems::POWER_KEY)
        .and_then(serde_json::Value::as_str)
}

/// R2688000: what a unit's next attack gives its controller through its "when this attacks" and "after this
/// attacks" hooks, as the root priced it (`attack_hook_prices`), keyed as `ActivationPrice`.
pub type AttackHookPrice = ActivationPrice;

/// R2564000, R2603000: one use of `unit`'s Activate by `prices` (`keyed_price`) while it has an ability and,
/// with Durability, a use left (R5223001: at 0 its Activates are refused and a Unit stands on, R5236001), and
/// is not Frozen forever, which bars it for good (R9570000, R2246000).
fn activation_price(state: &GameState, unit: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    keyed_price(state, w.activation, prices, &prices.activations, unit, || {
        !frozen_forever(unit)
            && !subsystems::abilities_of(state, unit).is_empty()
            && subsystems::durability_left(state, unit).is_none_or(|left| left > DURABILITY_SPENT_OUT)
    })
}

/// The price `entries` hold for `unit` (`priced_entry`, R5156000) while `live` says its face still earns
/// it, else 0 (0 too at a zero `weight` and for a card its root did not price).
fn keyed_price(
    state: &GameState,
    weight: f64,
    prices: &Prices,
    entries: &[ActivationPrice],
    unit: &CardInstance,
    live: impl FnOnce() -> bool,
) -> f64 {
    if weight == 0.0 {
        return 0.0;
    }
    match priced_entry(state, prices, entries, unit) {
        Some(entry) if live() => entry.price,
        _ => 0.0,
    }
}

/// R2688000: whether `card`'s face has a "when this attacks" or "after this attacks" hook. Not Frenzy
/// (R4799002): the hookless twin frenzies too, so the probe cannot measure it; the Taunt walk reads it.
fn has_attack_hook(state: &GameState, card: &CardInstance) -> bool {
    let script = script_of(state, card);
    script.when_attacks.is_some() || script.after_attack.is_some()
}

/// R2688000: `unit`'s next attack through its attack hooks, by `prices`, while `has_attack_hook`.
fn attack_hook_price(state: &GameState, unit: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    keyed_price(state, w.attack_hook, prices, &prices.attack_hooks, unit, || {
        has_attack_hook(state, unit)
    })
}

/// R3064000: what a Dormant card's awakening gives its controller through its "When this awakens" trigger, as
/// the root priced it (`awaken_prices`), keyed as `ActivationPrice`.
pub type AwakenPrice = ActivationPrice;

/// R3064000: whether `card`'s face has a "When this awakens" trigger (§6.2, `when_this_awakens`). A Dormant
/// card's script is its own: only its triggers' registration waits for the awakening (R1839000).
fn has_wake_trigger(state: &GameState, card: &CardInstance) -> bool {
    script_of(state, card)
        .triggers
        .iter()
        .any(|trigger| trigger.on.contains(&GameEventType::Awakened))
}

/// R3064000: `unit`'s awakening by `prices` while `has_wake_trigger` (`keyed_price`).
fn awaken_price(state: &GameState, unit: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    keyed_price(state, w.awaken, prices, &prices.awakenings, unit, || {
        has_wake_trigger(state, unit)
    })
}

/// R5247000: what the events a unit's text answers give its controller, as the root priced them
/// (`trigger_prices`), keyed as `ActivationPrice`.
pub type TriggerPrice = ActivationPrice;

/// R5247000: the events the root stages once each for a unit answering one, by its controller's side.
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

    /// The event types its staging emits that a trigger may name: `cardPlayed` and, once resolved,
    /// `cardResolved` (§10.5 steps 4 and 7), which most "after … plays" text answers.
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

/// R5247000: whether `card`'s face has a trigger on an event `staged` emits.
fn answers_staged(state: &GameState, card: &CardInstance, staged: Staged) -> bool {
    script_of(state, card)
        .triggers
        .iter()
        .any(|trigger| staged.answers().iter().any(|event| trigger.on.contains(event)))
}

/// R5247000: the `Staged::ALL` events `card`'s triggers answer; none while it `can_evolve`, since R4648000
/// prices that trigger as its Event road.
fn staged_events_of(state: &GameState, card: &CardInstance) -> Vec<Staged> {
    if can_evolve(state, card) {
        return Vec::new();
    }
    Staged::ALL
        .into_iter()
        .filter(|staged| answers_staged(state, card, *staged))
        .collect()
}

/// R5247000: whether `staged_events_of` is non-empty.
fn has_staged_trigger(state: &GameState, card: &CardInstance) -> bool {
    !staged_events_of(state, card).is_empty()
}

/// R7471000: whether backrow `card` answers staged events as a unit's text does: readable by `seat` (R185),
/// awake (R1839000), and neither a Unit by its face (R783006, R1081000) nor a Trap (R7322000).
fn answers_from_backrow(state: &GameState, card: &CardInstance, seat: PlayerId) -> bool {
    readable_by(state, card, seat)
        && card.slumber.is_none()
        && !is_standing_unit(state, card)
        && card_type_of_face(state, &card.def_id, card.radiant) != CardType::Unit
        && !is_trap_type(state, card)
        && has_staged_trigger(state, card)
}

/// R5247000: what the events `unit`'s text answers give, by `prices`, while `has_staged_trigger`.
fn trigger_price(state: &GameState, unit: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    keyed_price(state, w.trigger, prices, &prices.triggers, unit, || {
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

/// R4648000: one run of an unevolved card's Evolve text as the root priced it (`evolve_prices`) and the road
/// it read, keyed as `ActivationPrice`.
#[derive(Clone, Debug, PartialEq)]
pub struct EvolvePrice {
    pub def_id: String,
    pub radiant: bool,
    pub controller: PlayerId,
    pub price: f64,
    pub condition: EvolveCondition,
}

impl HullKeyed for EvolvePrice {
    fn def_id(&self) -> &str {
        &self.def_id
    }

    fn radiant(&self) -> bool {
        self.radiant
    }

    fn same_but_face(&self, card: &CardInstance) -> bool {
        self.controller == card.controller
    }
}

impl EvolvePrice {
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

/// R9126000: what the reward of a card's open quest `quest` gives its controller, as the root priced it
/// (`quest_prices`): keyed by quest too, since one card's quests follow each other.
#[derive(Clone, Debug, PartialEq)]
pub struct QuestPrice {
    pub def_id: String,
    pub radiant: bool,
    pub controller: PlayerId,
    pub quest: String,
    pub price: f64,
}

impl QuestPrice {
    fn is_on(&self, card: &CardInstance) -> bool {
        self.def_id == card.def_id && self.radiant == card.radiant && self.controller == card.controller
    }
}

/// R9126000: each open quest of `card`'s that can stand partway and its progress over its goal as the card
/// shows them (R9022000), in [0, 1]. Not a goal met in one go, nor different costs in one turn, whose count
/// ends with the turn.
fn quest_shares(state: &GameState, card: &CardInstance) -> Vec<(String, f64)> {
    let Some(memory) = subsystems::quest_memory_of(card) else {
        return Vec::new();
    };
    let Some(book) = subsystems::quest_book_of(state, card) else {
        return Vec::new();
    };
    memory
        .active
        .into_iter()
        .filter_map(|id| {
            let quest = subsystems::quest_def_of(&book, &id)?;
            if matches!(quest.goal, subsystems::QuestGoal::DifferentCostsInTurn { .. }) {
                return None;
            }
            let (progress, goal) = subsystems::shown_progress_of(state, card, quest);
            (goal > 1).then(|| (id, (f64::from(progress) / f64::from(goal)).clamp(0.0, 1.0)))
        })
        .collect()
}

/// R9126000: `player`'s cards on the field whose quests `seat` can see: its acting units, one standing in the
/// backrow among them (R1081000), then its other face-up backrow cards.
fn quest_holders(state: &GameState, player: PlayerId, seat: PlayerId) -> Vec<&CardInstance> {
    let mut cards = acting_units_of(state, player);
    cards.extend(
        state.players[player]
            .backrow
            .iter()
            .flatten()
            .filter(|card| !is_standing_unit(state, card)),
    );
    cards.retain(|card| {
        subsystems::is_acting_on_field(state, card)
            && match card.zone {
                Zone::Field {
                    row: Row::Backrow, ..
                } => readable_by(state, card, seat),
                _ => true,
            }
    });
    cards
}

/// R9126000: `player`'s open quests by `prices`: each reward's price times the square of its quest's share, so
/// the last steps count most, inside the card's Brittle and Plague share. R9740000: a card changed since the root
/// reads each quest's price there, a Fuse keeping only the kept card's quests.
fn quests_worth(
    state: &GameState,
    player: PlayerId,
    seat: PlayerId,
    w: &EvalWeights,
    prices: &Prices,
) -> f64 {
    if !prices.quests.iter().any(|entry| entry.controller == player) {
        return 0.0;
    }
    let mut worth = 0.0;
    for card in quest_holders(state, player, seat) {
        // The entries first: reading a quest line clones it.
        let root = prices.changed_from(state, card);
        let as_root = |entry: &QuestPrice| {
            entry.controller == card.controller
                && root.is_some_and(|root| entry.def_id == root.def_id && entry.radiant == root.radiant)
        };
        if !prices
            .quests
            .iter()
            .any(|entry| entry.is_on(card) || as_root(entry))
        {
            continue;
        }
        let earned: f64 = quest_shares(state, card)
            .iter()
            .filter_map(|(id, share)| {
                let mut open = prices.quests.iter().filter(|entry| entry.quest == *id);
                let entry = open
                    .clone()
                    .find(|entry| entry.is_on(card))
                    .or_else(|| open.find(|entry| as_root(entry)))?;
                Some(entry.price * share * share)
            })
            .sum();
        if earned != 0.0 {
            worth += brittle_share(card, w).min(plague_share(state, card, w)) * earned;
        }
    }
    worth
}

/// R3551000: what a free card costs, the cost C+ #49 Jay Fungus counts.
const FREE_COST: i32 = 0;

/// R4648000: the health the root's damage probe (`evolve_condition`) leaves a unit on.
const PROBE_HEALTH: i32 = 1;

/// R4648000: the share of `player`'s unit zones with no room (a GIGA-covered or slash-voided zone is full, as
/// S+ #2 Lone Drifter reads it); 0 with no zones.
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

/// R4648000: how close `unit` stands to evolving by `condition`, in [0, 1]: the share of its side's zones
/// filled, of the (0) Cost cards it needs held, or of its health lost (under ½ until "below half health"
/// holds); `evolve_event_share` for an event.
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

/// R4648000, R3536003: `unit`'s coming evolution by `prices` while it `can_evolve`: one run's price times its
/// runs now (1 + its controller's evolution multiplier's extra runs, floored at 0) times `evolve_closeness`.
/// 0 with no entry or a zero `evolve` weight. R9740000: a card changed since the root reads the entry it read
/// there, else an ingredient's; one fused since waits on an `Event`, since a Fuse drops its "Evolves when".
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
    let exact = prices.evolutions.iter().find(|entry| entry.is_for(unit));
    let read = exact.map(|entry| (entry, entry.condition)).or_else(|| {
        let root = prices.changed_from(state, unit)?;
        let entry = root_entry(&prices.evolutions, root, unit)
            .or_else(|| part_entry(state, &prices.evolutions, unit))?;
        let fused = root.def_id != unit.def_id;
        Some((
            entry,
            if fused {
                EvolveCondition::Event
            } else {
                entry.condition
            },
        ))
    });
    let Some((entry, condition)) = read else {
        return 0.0;
    };
    if !can_evolve(state, unit) {
        return 0.0;
    }
    let runs = 1 + extra_runs(state, unit.controller, Multiplied::Evolutions).max(0);
    entry.price * f64::from(runs) * evolve_closeness(state, unit, view, condition, w)
}

/// R3540001, R7203000: one round of ticks on a unit and whether it spent the Divine Shield: both pierce
/// Armor, `cap` holds each hit (R2179005), an unspent `shield` negates the first, the pools at `pool`
/// (R4064000) soak what they can. The Burn ticks first when `burn_first` (R7203005).
fn tick_damage(
    cap: Option<i32>,
    burn: i32,
    toxic: i32,
    burn_first: bool,
    shield: &mut bool,
    pool: i32,
) -> (i32, bool) {
    let mut taken: i32 = 0;
    let mut popped = false;
    let mut left = pool;
    let order = if burn_first { [burn, toxic] } else { [toxic, burn] };
    for amount in order {
        if amount <= 0 {
            continue;
        }
        if *shield {
            *shield = false;
            popped = true;
            continue;
        }
        taken = taken.saturating_add(soaked(&mut left, cap.map_or(amount, |cap| amount.min(cap))));
    }
    (taken, popped)
}

/// R7203005: whether `unit`'s Burn ticks at this turn's end.
fn burns_this_turn(state: &GameState, unit: &CardInstance) -> bool {
    state.active == unit.controller
}

/// R3822000: `value` (a unit's worth inside its Brittle share) less what its Burn and Toxic deal over the
/// next `AI_AFFLICTION_TICKS` ticks (`tick_damage`), up to `counted_health`, and the share it keeps: 1, or `1
/// − unit_doomed / n` when the nth tick kills it (`tick_destroys`). Burn hits in the first round only, at the
/// end of its controller's turn (R4154000, R7203000), Toxic at each of their turn starts (R3540001), each
/// piercing and within the unit's cap (R2179005); a spent Divine Shield's worth goes; an Indestructible unit
/// takes none. With `w.pool_and_conversion_read` the pools soak each tick, refilled first (R4064000). Nothing
/// is read with no counter or both weights at 0. `health_weight` is the caller's per point of health.
fn afflicted(
    state: &GameState,
    unit: &CardInstance,
    view: &UnitView,
    value: f64,
    health_weight: f64,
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
    let burn_first = burns_this_turn(state, unit);
    let mut shield = has_keyword(&view.keywords, KeywordKind::DivineShield);
    let mut spent = 0.0;
    let mut taken: i32 = 0;
    let mut share = 1.0;
    for tick in 1..=AI_AFFLICTION_TICKS {
        let burning = burning_at(burn, tick);
        let (hit, popped) = tick_damage(cap, burning, toxic, burn_first, &mut shield, pool);
        if popped {
            spent = w.keyword.divine_shield;
        }
        taken = taken.saturating_add(hit);
        if tick_destroys(view, taken) {
            share = 1.0 - w.unit_doomed / f64::from(tick);
            break;
        }
    }
    let lost = spent + health_weight * f64::from(taken).min(counted_health(view, w));
    (value - w.unit_affliction * lost, share)
}

/// R5223001: the health `unit_worth` counts on `view`'s unit, the most `afflicted`'s ticks can take: its
/// health less the Fragile points `keyword.fragile` already prices (`fragile_points`).
fn counted_health(view: &UnitView, w: &EvalWeights) -> f64 {
    let health = f64::from(view.health.max(0));
    if !has_keyword(&view.keywords, KeywordKind::Fragile) {
        return health;
    }
    health + w.keyword.fragile * f64::from(fragile_points(&view.keywords, view.health))
}

/// R5236010: whether ticks dealing `view`'s unit `taken` in all (past shield, Armor, cap and pools) destroy
/// it: `taken` reaches its health, or is ≥ 1 on a Fragile unit (through the layers; §4.4 step 7: any damage
/// destroys one, a sourceless tick's too).
fn tick_destroys(view: &UnitView, taken: i32) -> bool {
    taken >= view.health || (taken > 0 && has_keyword(&view.keywords, KeywordKind::Fragile))
}

/// R4154000, R7203000: the Burn the `tick`th projected round deals: all of it in the first (a Burn hits once,
/// at the end of its controller's turn, and is removed), none after.
fn burning_at(burn: i32, tick: i32) -> i32 {
    if tick == 1 { burn } else { 0 }
}

/// R9570000: the share of its Health and Armor `unit` still counts: `frozen_forever_share` when it is Frozen
/// forever and has no Taunt through the layers (Defense Position's included, §4.1), else 1.
fn body_share(unit: &CardInstance, view: &UnitView, w: &EvalWeights) -> f64 {
    if frozen_forever(unit) && !has_keyword(&view.keywords, KeywordKind::Taunt) {
        w.frozen_forever_share
    } else {
        1.0
    }
}

/// One unit's board worth: stats through the layers and keywords (AI_EVAL), Spell Damage per point, and its
/// Activate (R2564000), answered events (R5247000), attack hooks while it may attack (R2688000) and evolution
/// (R4648000), inside its Brittle and Burn/Toxic shares (R3822000); then its Death (R2424000) and one
/// turn-hook firing (R2565000). Every term in Health or Armor is at its `body_share` (R9570000).
pub fn unit_worth(state: &GameState, unit: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    unit_worth_in(&AuraTable::lazy(state), unit, w, prices)
}

/// `unit_worth` through one evaluation's `AuraTable`.
fn unit_worth_in(auras: &AuraTable<'_>, unit: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    let state = auras.state();
    let view = auras.read(unit);
    let weights = &w.keyword;
    let body = body_share(unit, &view, w);
    let (health_weight, armor_weight) = (w.health * body, w.armor_point * body);
    let mut value = health_weight * f64::from(view.health) + armor_weight * f64::from(view.armor);
    let swings = can_swing(state, unit, &view, w);
    if swings {
        // §4.1: a Defense-Position unit strikes back in full but must spend a switch's exertion to attack, so
        // part of its attack counts; a Deft unit's all (R49, `deftDefenseAttacks`).
        let deft = w.deft_defense_attacks && deft_in_defense(&view);
        let share = if view.position == Position::Def && !deft {
            w.defense_attack_share
        } else {
            1.0
        };
        value += w.attack * f64::from(view.attack) * share;
        // R5865500: a crit's expected extra damage, at the live odds (Bad Luck Protection and luck read).
        value += weights.crit
            * w.attack
            * f64::from(view.attack)
            * share
            * crit_expected_share(crit_odds_in(state, unit, &view.keywords));
    }
    value = with_keywords(value, &view.keywords, view.health, health_weight, w);
    // R6714000: Cleave by what its splash can meet, once however often the view lists it.
    if w.cleave_board_read && has_keyword(&view.keywords, KeywordKind::Cleave) {
        let listed = view
            .keywords
            .iter()
            .filter(|keyword| keyword.kind() == KeywordKind::Cleave)
            .count();
        value += cleave_price(auras, unit, &view.keywords, swings, w) - weights.cleave * listed as f64;
    }
    // §4.1: Defense Position's Taunt and Armor +1 are worth the damage they soak, which `face_threat` and the
    // reply count, so only `positionGrants` here. `defenseOwnTauntKept` keeps a unit's own Taunt in full and
    // discounts Armor only when on the body.
    if view.position == Position::Def {
        let taunts = has_keyword(&view.keywords, KeywordKind::Taunt);
        if !w.defense_own_taunt_kept {
            if taunts {
                value -= (1.0 - w.position_grants) * (weights.taunt + armor_weight);
            }
        } else {
            if taunts && !has_keyword(&card_keywords(state, unit), KeywordKind::Taunt) {
                value -= (1.0 - w.position_grants) * weights.taunt;
            }
            if view.armor > 0 {
                value -= (1.0 - w.position_grants) * armor_weight;
            }
        }
    }
    // R2564000: inside the Brittle share, as are the next three: a crumbled card has no coming uses.
    value += w.activation * activation_price(state, unit, w, prices);
    // R2688000: only while it may attack.
    if swings {
        value += w.attack_hook * attack_hook_price(state, unit, w, prices);
    }
    // R5247000: ungated by `swings`: a unit that cannot attack still answers.
    value += w.trigger * trigger_price(state, unit, w, prices);
    // R4648000: by closeness: a crumbled card never evolves.
    value += w.evolve * evolve_price(state, unit, &view, w, prices);
    // §10.1: counters count outside the Brittle share (Fed Fauci's Plague Counters are banked mana), as do
    // its Death (R2424000) and one turn-hook firing (R2565000; a harmful one a debt). R3822000: less Burn and
    // Toxic; a unit a tick kills keeps the smaller of that share and its Brittle one. R4154402: a Living
    // Bomb's doomed unit keeps Brittle 1's share too, and its Plague Counters bank it nothing.
    let (value, doom) = afflicted(state, unit, &view, value, health_weight, w);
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

/// R6714000: a unit's Cleave by the most neighbours its splash meets on an opposing Unit it may attack; none
/// when it cannot swing or its Cleave lapses. Never `trade_value`, which reads `unit_worth`.
fn cleave_price(
    auras: &AuraTable<'_>,
    unit: &CardInstance,
    keywords: &[Keyword],
    swings: bool,
    w: &EvalWeights,
) -> f64 {
    let state = auras.state();
    if !swings || cleave_lapses(auras, unit) {
        return 0.0;
    }
    let meets = active_units_of(state, unit.controller.opponent())
        .into_iter()
        .filter(|target| aim_restriction_in(auras, unit, StrikeAim::Unit(target)).is_ok())
        .map(|target| cleaved_neighbours_in(state, keywords, target, w.giga_cleave_read).len())
        .max()
        .unwrap_or(0);
    w.keyword.cleave * (AI_CLEAVE_BASE_SHARE + AI_CLEAVE_NEIGHBOUR_SHARE * meets as f64)
}

/// R6714000: whether `unit`'s Cleave is gone by its controller's next turn start: its view lacks Cleave
/// without this turn's buff (R4587000) and the timed grants spent by then (R5237001).
fn cleave_lapses(auras: &AuraTable<'_>, unit: &CardInstance) -> bool {
    let state = auras.state();
    let cleaves = |keywords: &[Keyword]| has_keyword(keywords, KeywordKind::Cleave);
    let this_turn = turn_buff_of(state, unit).is_some_and(|buff| cleaves(&buff.keywords));
    let timed = timed_buffs_of(state, unit)
        .iter()
        .any(|buff| cleaves(&buff.keywords));
    if !this_turn && !timed {
        return false;
    }
    let controller = unit.controller;
    let starts_by = |player: PlayerId| i32::from(player == controller || state.active == controller);
    let mut kept = unit.clone();
    kept.turn_buff = None;
    if let Some(buffs) = kept.timed_buffs.as_mut() {
        buffs.retain(|buff| {
            state.players[buff.player].turns_started + starts_by(buff.player) < buff.until_turns_started
        });
    }
    !cleaves(&auras.read(&kept).keywords)
}

/// B3.4, R65: the crystals the card's own `costMod` moves its cost by (floored at 0): +1 for a Degrade's, −1
/// for an Upgrade's, 0 for an X-cost card.
fn cost_shift(state: &GameState, card: &CardInstance) -> i32 {
    if card.cost_mod == 0 {
        return 0;
    }
    match own_cost(state, card) {
        None => 0,
        Some(own) => own.max(0) - (own - card.cost_mod).max(0),
    }
}

/// R7320001: the crystals an own hand card's price stands from its printed cost, dearer positive:
/// `cost_shift` with no `costOverride`, else `own_cost` less `printed_cost`, each floored at 0 and read within
/// `cap`. 0 for an X cost.
fn price_shift(state: &GameState, card: &CardInstance, cap: f64) -> f64 {
    if override_of(card).is_none() {
        return f64::from(cost_shift(state, card));
    }
    match own_cost(state, card) {
        None => 0.0,
        Some(own) => f64::from(own.max(0)).min(cap) - f64::from(printed_cost(state, card).max(0)).min(cap),
    }
}

/// R7993000, R7767000: a held Trace's price, `None` for any other card or with the reading off.
fn held_trace_cost(state: &GameState, card: &CardInstance, def: &CardDef, w: &EvalWeights) -> Option<f64> {
    (w.trace_cost_read && def.tags.contains(&Tag::Trace) && never_played(state, card))
        .then(|| trace_cost(def.rarity))
}

/// R7993000, R7767002: `price_shift` for a Trace, its set cost read against `price`.
fn trace_price_shift(card: &CardInstance, price: f64, cap: f64) -> f64 {
    let set = override_of(card).or_else(|| contract_of(&card.def_id).map(|_| 0));
    set.map_or(0.0, |set| f64::from(set.max(0)).min(cap) - price.min(cap))
}

/// R5246000, B3.4, R386: the open Nerfs on hand `card`, each a written step that made it worse for its
/// holder: a crystal dearer (R65), each `TUNE_STAT_TOTAL` (or part) its attack plus health stands below its
/// face, a non-harmful keyword lost or a harmful one gained (a Nerf's Crater, R2657005), and a numbered
/// keyword, X or declared number stepped the worse way (more is better but for Tribute; a declared number by
/// its `better`). An Upgrade's write cancels a Nerf on the same number. Secret Nerfs (`hidden_nerfs`,
/// R1845000) are never read; a placeholder carries none.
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

/// R3695000: a passed line's `float`, at `w.float_discount` a crystal, per crystal it cut off an own "Float
/// reduces cost" card still dearer than the seat's crystals (`mana.max`, never the handicap, R180). The cut
/// is read on `costMod` after the turn, so the cost before is `own_cost + cut`; none for an X cost.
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

/// A Unit's worth by its own stats and keywords at `unit_worth`'s weights, with no layers or damage.
pub(crate) fn face_worth(attack: i32, health: i32, keywords: &[Keyword], w: &EvalWeights) -> f64 {
    let mut value = w.health * f64::from(health) + w.armor_point * f64::from(armor_of(keywords));
    if !has_keyword(keywords, KeywordKind::CantAttack) {
        value += w.attack * f64::from(attack);
        // R5865500: at the printed odds.
        value +=
            w.keyword.crit * w.attack * f64::from(attack) * crit_expected_share(printed_crit_odds(keywords));
    }
    with_keywords(value, keywords, health, w.health, w)
}

/// `value` plus each keyword's weight in order, Spell Damage's by its n. Fragile's is per point of `health`
/// past `AI_FRAGILE_KEPT_HEALTH`, as a share of `health_weight`, since any damaging hit destroys a Fragile unit
/// (R5223001, R5236010); none on an Indestructible unit, which that hit spares (R69).
fn with_keywords(
    mut value: f64,
    keywords: &[Keyword],
    health: i32,
    health_weight: f64,
    w: &EvalWeights,
) -> f64 {
    for keyword in keywords {
        if let Some(weight) = w.keyword.of(keyword.kind()) {
            value += match keyword {
                Keyword::Fragile => weight * health_weight * f64::from(fragile_points(keywords, health)),
                // R5865500: priced by its attack in `unit_worth` and `face_worth`.
                Keyword::Crit { .. } => 0.0,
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

/// What an own hand card's entering face is worth over its printed base face (`face_worth`): the
/// running face (§5.2) with the buffs and tuning it carries onto the field (§10.4 layers 1 and 4) and its
/// keywords. 0 unless both faces are Units (B2.7). R5224003: at its `landing_share`.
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

/// R5224003: the share of its awake worth a hand card keeps on landing: R2380000's `slumber_share` of the
/// Dormant countdown it would enter with (its declared `dormant` read, R386), or 1.
fn landing_share(state: &GameState, card: &CardInstance, w: &EvalWeights) -> f64 {
    let mut landed = card.clone();
    start_slumber_on_field(state, &mut landed, true);
    landed
        .slumber
        .as_ref()
        .map_or(1.0, |slumber| slumber_share(slumber, w))
}

/// An own hand card: a Temporary one (R637) at `temporary_discount` off, a Radiant one plus
/// `radiant_in_hand`, a two-Unit-faced one plus `radiant_face_share` of `face_uplift`.
pub(crate) fn hand_card_value(state: &GameState, card: &CardInstance, w: &EvalWeights) -> f64 {
    doomed_hand_card_value(state, card, false, 0, w)
}

/// `hand_card_value`; while a delayed discard of the hand waits (`doomed`), the card keeps the smaller
/// of Temporary's share and `doomed_hand_discount`'s. R5865502: a Cast on Discard card keeps its whole worth.
/// R9124000: each crystal `past_reach` takes one off the cost it counts, never below 0, and while any is owed
/// a cheaper price earns nothing. A Marketplace contract is read as a Trace is, by the card it gives.
fn doomed_hand_card_value(
    state: &GameState,
    card: &CardInstance,
    doomed: bool,
    past_reach: i32,
    w: &EvalWeights,
) -> f64 {
    let def = find_def(Some(state), &card.def_id);
    // R10343018: a contract counts as the least card it may give, for (0), so playing one never loses worth.
    let trace = contract_of(&card.def_id)
        .map(|(_, contract)| f64::from(contract.least_cost))
        .or_else(|| def.and_then(|def| held_trace_cost(state, card, def, w)));
    let cost = match def {
        None => w.opponent_hand_cost,
        Some(def) => trace.unwrap_or_else(|| f64::from(query_cost(def))),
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
    // R7320001: a `costOverride` counts as its `costMod` does.
    let shift = match (def, trace) {
        (None, _) => 0.0,
        (Some(_), Some(price)) => w.hand_cost_delta * trace_price_shift(card, price, w.hand_cost_cap),
        (Some(_), None) => w.hand_cost_delta * price_shift(state, card, w.hand_cost_cap),
    };
    let counted = (cost.min(w.hand_cost_cap) - f64::from(past_reach)).max(0.0);
    let shift = if past_reach > 0 { shift.max(0.0) } else { shift };
    // No reading at a zero share.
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
    // A hand a delayed discard will empty loses what a Temporary card does, once. R5865502: a Cast on Discard
    // card loses nothing to either discard: it is cast for free.
    let kept = if def.is_some() && casts_on_discard(state, card) {
        1.0
    } else if doomed {
        temporary.min(1.0 - w.doomed_hand_discount)
    } else {
        temporary
    };
    // A card that owes an extra turn once cast (R846), as the build finds it.
    let turn = if is_extra_turn_card(identity_of(&card.def_id)) {
        w.extra_turn_in_hand * w.extra_turn
    } else {
        0.0
    };
    (w.hand_card + w.hand_per_cost * counted + radiant + uplift + turn - shift)
        * brittle_share(card, w)
        * kept
}

/// R4154400, R4812000, §2.3: the crystals a turn adds to a seat's maximum while its crystal count is under its
/// cap (`next_turn_crystals`).
const CRYSTALS_PER_TURN: i32 = 1;

/// R4154400, R4812000, §2.3: the crystals `side`'s next refresh brings, from public counts, never the
/// handicap (R180): this turn's maximum, plus `CRYSTALS_PER_TURN` while its count under the cap (the maximum
/// less `mana.perm_mod` and crystals stolen past the cap, R4331001) is below `MAX_MANA` plus the seat's cap
/// raise (`mana_cap_bonus`, FvH #18, R5223000), moved by `rider_crystals`. Temporary mana and §2.3's floor at
/// 0 are not counted.
pub(crate) fn next_turn_crystals(side: &PlayerState) -> i32 {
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

/// R4154400: whether `card` in `seat`'s hand is a dead Tradable card: Tradable now (lent ones included,
/// R1864002) with an own cost that neither this turn's crystals nor the next refresh's pay (R4812000), or one
/// the field cards tell it to trade (R9131020), or a clear it does not want cast (R10232011).
/// A Trade swaps it for a draw (R2657003), so the move order tries it before the plays.
pub fn dead_in_hand(state: &GameState, seat: PlayerId, card: &CardInstance) -> bool {
    (own_cost(state, card).is_some_and(|cost| cost > next_turn_crystals(&state.players[seat]))
        || traded_by_field_cards(state, seat, card)
        || unwanted_clear(state, seat, card))
        && is_tradable(state, card)
}

/// R10232011: whether `card` is a clear that discards the hand (`AI_TRADED_CLEARS`) and `seat` has none of the
/// reasons to cast it: Cast on Discard cards enough to set off, a hand too small to miss, or a blow coming next
/// turn that takes its hero to 0.
fn unwanted_clear(state: &GameState, seat: PlayerId, card: &CardInstance) -> bool {
    if !AI_TRADED_CLEARS.contains(&identity_of(&card.def_id)) {
        return false;
    }
    let side = &state.players[seat];
    let others = || side.hand.iter().filter(|held| held.id != card.id);
    others().count() > AI_TRADED_CLEAR_SMALL_HAND
        && others().filter(|held| casts_on_discard(state, held)).count() < AI_TRADED_CLEAR_DISCARD_CASTS
        && face_threat(state, seat.opponent()) < effective_life(state, seat)
}

/// R9131020: whether `card` is one the field cards tell `seat` to trade (`AI_TRADED_BY_FIELD_CARDS`): its own
/// backrow holds a Field Spell or a Field Trap, or its opponent shows none. An enemy face-down card is not read.
fn traded_by_field_cards(state: &GameState, seat: PlayerId, card: &CardInstance) -> bool {
    let holds = |player: PlayerId| {
        state.players[player].backrow.iter().flatten().any(|held| {
            readable_by(state, held, seat)
                && matches!(
                    card_type_of(state, held),
                    CardType::FieldSpell | CardType::FieldTrap
                )
        })
    };
    AI_TRADED_BY_FIELD_CARDS.contains(&identity_of(&card.def_id)) && (holds(seat) || !holds(seat.opponent()))
}

/// R9124000: the most crystals `side` can count on, from public counts, never the handicap (R180): this turn's
/// maximum, the cap its count grows to (`MAX_MANA` plus its raise, `mana.perm_mod` and the crystals stolen past
/// it) or its next refresh's (`next_turn_crystals`, which a rider may lift past both), whichever is most.
fn crystal_reach(side: &PlayerState) -> i32 {
    let cap =
        MAX_MANA + side.mana_cap_bonus.unwrap_or(0) + side.mana.perm_mod + stolen_mana_crystals_of(side);
    side.mana.max.max(cap).max(next_turn_crystals(side))
}

/// R9124000: the crystals `card` in `seat`'s hand costs past `crystal_reach`, by its own cost or its printed
/// one, the lower, since `price_shift` charges a hike. 0 for a card whose own cost, or price now, is within
/// reach; a price rule that leaves it past the reach brings it no nearer (R9125000). 0 too for one priced
/// another way: an X cost, a "Float reduces cost" card (`float_credit`, R3695000), a Cast on Discard
/// card (R5865502) and a dead Tradable one (R4154400). R9280009: counted down from the reach, not from
/// `hand_cost_cap` past it.
fn crystals_past_reach(state: &GameState, seat: PlayerId, card: &CardInstance, w: &EvalWeights) -> i32 {
    if !w.hand_cost_reach || find_def(Some(state), &card.def_id).is_none() {
        return 0;
    }
    let reach = crystal_reach(&state.players[seat]);
    let Some(own) = own_cost(state, card).filter(|own| *own > reach) else {
        return 0;
    };
    if effective_cost(state, card, CostOptions::default()) <= reach {
        return 0;
    }
    let past = own.min(printed_cost(state, card)) - reach;
    let priced_another_way = || {
        casts_on_discard(state, card)
            || dead_in_hand(state, seat, card)
            || script_of(state, card)
                .hand_triggers
                .iter()
                .any(|trigger| trigger.lowers_cost_on_float)
    };
    if past <= 0 || priced_another_way() {
        0
    } else {
        past + (printed_cost(state, card).min(w.hand_cost_cap as i32) - reach).max(0)
    }
}

/// An own hand card in `material`: `doomed_hand_card_value` less what it costs past the seat's reach
/// (`crystals_past_reach`), a dead Tradable card at `dead_tradable_discount`
/// off (R4154400). R4410001: Stinkyscape #89 Spice's Credits count once its play or discard gains them;
/// R4440002: at `credits_card_discount` off, as any card paying Credits as a Resource does. No reading at a
/// zero share.
fn own_hand_card_value(
    state: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    doomed: bool,
    w: &EvalWeights,
) -> f64 {
    let past_reach = crystals_past_reach(state, seat, card, w);
    let value = doomed_hand_card_value(state, card, doomed, past_reach, w);
    // R9686000: unusable until its Bind ends.
    let value = match bound_turns(card) {
        Some(turns) => value * (1.0 - AI_BOUND_TURN_DISCOUNT * f64::from(turns)).max(0.0),
        None => value,
    };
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

/// R3951100: whether a Feng Shui acts on either side (Meditative #40, R984), the cheap first ask.
pub(crate) fn feng_shui_acts(state: &GameState) -> bool {
    PLAYER_IDS
        .into_iter()
        .any(|player| acting_with_flag(state, player, Feature::feng_shui, |flags| flags.feng_shui))
}

/// R3951100: how acting Feng Shuis would judge `seat`'s face-up play of `card` now by its element against the
/// seat's last (R981–R984): the verdict and the hits on the seat's hero (R985), or `None` when none judges
/// it.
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

/// R3951100: what `seat`'s next face-up play is worth while a Feng Shui acts: the best verdict its last
/// element gives a card of its own hand (the enemy's is hidden; R981): a reward what the card would gain as
/// Radiant (R983), a punishment its hits on `hero_value`'s curve, never below 1 life (R985), a neutral one
/// nothing. The best alone, as the seat picks its first card, and no Rock to come (R9280007).
fn feng_shui_outlook(state: &GameState, seat: PlayerId, w: &EvalWeights) -> f64 {
    if !feng_shui_acts(state) {
        return 0.0;
    }
    let life = effective_life(state, seat);
    let start = starting_life(state, seat);
    state.players[seat]
        .hand
        .iter()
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

/// R962: the steps a Jade Counter at `jade` has climbed toward its next uncrossed threshold; it only rises
/// (R961): toward JADE_BEAUTY_AT, then JADE_ASCEND_AT, then none.
fn jade_steps(jade: i32) -> i32 {
    if jade < JADE_BEAUTY_AT {
        jade
    } else if jade < JADE_ASCEND_AT {
        jade - JADE_BEAUTY_AT
    } else {
        0
    }
}

/// R844: the crystals `side` loses to the refreshes it must still lose past this turn's (this turn's is in
/// its mana), each at `mana.max`, not the handicapped maximum (R180); the first also loses its rider, ≥ 0.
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

/// §9.9, R5122000: the unconditional price hikes on `side`'s cards in its coming turn (IA #123 Cost
/// Injection, IA #144 Total Compromise, IA #225 Root Kit, C+ T-AI-7 Alignment Tax): pending NextTurnOf
/// CostRule modifiers with amount > 0 and no types, minCost, created-only filter, set_to or
/// from_opponents_deck limit.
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
        // R48, R5122000: NextTurnOf expires at cleanup once turn > from_turn and of == player
        // (modifiers::expire_modifiers), so the hike is pending until player's taxed turn begins and at its
        // start before any play (extra turns and own-turn self-tax included).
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
            || rule.def_id.is_some()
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

/// R9131020: the deals taken with the Deals with the Devil in `side`'s graveyard: their plays (R429), so one
/// discarded unplayed counts none.
pub fn deals_taken(side: &PlayerState) -> i32 {
    side.graveyard
        .iter()
        .filter(|card| identity_of(&card.def_id) == AI_DEAL_CARD)
        .map(times_played_of)
        .sum()
}

/// R5353000, §6.3, R688: the plays `player`'s coming turn loses to Locks on its empty unit zones: of the
/// zones a play could enter but for a Lock (empty, no GIGA cover, R3546000; no void or hole, R3554000;
/// unreserved, R64), `open` are unLocked, and the expected `min(hand, AI_LOCKED_PLAYS)` plays past `open` are
/// lost. Reads only the hand's public count (R185).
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

/// R945, R7777001: the unit lanes of `player` whose Lock a card already lifts: those a pending Showdown of
/// either player lists, and those an Entrench on that side's field remembers.
fn lifting_lanes(state: &GameState, player: PlayerId) -> Vec<i32> {
    let lane_of = |lane: &Value| lane.as_i64().and_then(|lane| i32::try_from(lane).ok());
    let showdown = state
        .delayed
        .iter()
        .filter(|entry| entry.resume.step == AI_LIFT_STEP)
        .filter_map(|entry| entry.resume.data.get(AI_LIFT_ZONES_KEY)?.as_array())
        .flatten()
        .filter(|zone| {
            zone.get("player").and_then(Value::as_str) == Some(player.as_str())
                && zone.get("row").and_then(Value::as_str) == Some(Row::Units.as_str())
        })
        .filter_map(|zone| lane_of(zone.get("lane")?));
    let entrench = BOTH_ROWS
        .into_iter()
        .flat_map(|row| slots_of(player, row))
        .filter_map(|slot| card_at(state, slot))
        .flat_map(|card| &card.memory)
        .filter(|(key, _)| key.split('@').next() == Some(AI_ENTRENCH_LOCKED_KEY))
        .filter_map(|(_, lanes)| lanes.as_array())
        .flatten()
        .filter_map(lane_of);
    showdown.chain(entrench).collect()
}

/// R9571000, §3.2: how much of `player`'s unit row Locks that last hold shut, 0 for none to 1 for all of it.
/// A Lock on an empty zone counts one and on a filled one `AI_FILLED_LOCK_SHARE`; `held` of them come to
/// `held * (held + 1) / 2` over the whole row's, so each counts more than the one before. A Lock a card
/// already lifts (`lifting_lanes`) counts nothing, nor one in the void (R3554002) or the hole (R3554000).
pub fn lasting_locks(state: &GameState, player: PlayerId) -> f64 {
    if !state.players[player].locks.units.contains(&true) {
        return 0.0;
    }
    let lifting = lifting_lanes(state, player);
    let held: f64 = slots_of(player, Row::Units)
        .into_iter()
        .filter(|slot| is_locked(state, *slot) && !lifting.contains(&slot.lane))
        .filter(|slot| !in_hole(state, *slot) && !is_void(state, *slot))
        .map(|slot| {
            if takes_move(state, slot) {
                1.0
            } else {
                AI_FILLED_LOCK_SHARE
            }
        })
        .sum();
    let row = f64::from(UNIT_ZONES);
    held * (held + 1.0) / (row * (row + 1.0))
}

/// R844, R5122000, R5353000, §2.3, §9.9: what `side`'s coming refreshes will or will not give: its rider
/// either way; against it, the refreshes still to lose, unconditional price hikes and, for the seat's
/// opponent alone before its turn, `locked_unit_plays` (the seat's own Locks meet its plays in
/// `legal_actions`; Showdown's lift at the caster's turn start, R945).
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

/// R844, §2.3: `coming_refreshes` for `seat` less its enemy's, the part of `evaluate` they spend as they run;
/// `reply_score` takes it from the line's end.
pub fn coming_mana(state: &GameState, seat: PlayerId, w: &EvalWeights) -> f64 {
    coming_refreshes(state, seat, seat, &state.players[seat], w)
        - coming_refreshes(state, seat, seat.opponent(), &state.players[seat.opponent()], w)
}

/// R437, R9517000: what `player`'s delayed effects bank by the enemy units they mark, each once: an Allure
/// with room to land (`steal_lands`) `allured_share` of the `unit_worth`, any other mark `marked_share`. A unit
/// a destroy marks too is a destroy, whichever came first. Not counted: a `redact`-dropped entry (R185), a mark
/// on a hand card (R1141), backrow card or own unit, an unmarked effect (countdowns are `reply_score`'s), or a
/// delayed destroy on a unit Indestructible now (R46).
fn marked_enemy_worth(auras: &AuraTable<'_>, player: PlayerId, w: &EvalWeights, prices: &Prices) -> f64 {
    let state = auras.state();
    let Some(marks) = state.marks.as_ref().filter(|marks| !marks.is_empty()) else {
        return 0.0;
    };
    let enemy = active_units_of(state, player.opponent());
    let mut steals: Vec<(u32, &CardInstance)> = Vec::new();
    let mut destroys: Vec<&CardInstance> = Vec::new();
    let mut others: Vec<&CardInstance> = Vec::new();
    for mark in marks {
        let Some(entry) = state
            .delayed
            .iter()
            .find(|entry| entry.id == mark.delayed_id && entry.owner == player)
        else {
            continue;
        };
        let Some(unit) = enemy.iter().copied().find(|unit| unit.id == mark.instance_id) else {
            continue;
        };
        let hook = entry.resume.hook.as_str();
        if hook == DELAYED_DESTROY_HOOK && auras.unit_has(unit, KeywordKind::Indestructible) {
            continue;
        }
        if mark.mark == ALLURE_MARK {
            steals.push((entry.seq, unit));
        } else if hook == DELAYED_DESTROY_HOOK || hook == DELAYED_KILL_DEADLINE_HOOK {
            destroys.push(unit);
        } else {
            others.push(unit);
        }
    }
    // R68: the steals take their zones in the order they resolve.
    steals.sort_by_key(|(seq, _)| *seq);
    let mut counted: Vec<&str> = Vec::new();
    let mut taken: Vec<ZoneSlot> = Vec::new();
    let mut worth = 0.0;
    let ordered = destroys
        .into_iter()
        .map(|unit| (unit, false))
        .chain(steals.into_iter().map(|(_, unit)| (unit, true)))
        .chain(others.into_iter().map(|unit| (unit, false)));
    for (unit, stolen) in ordered {
        if counted.contains(&unit.id.as_str()) {
            continue;
        }
        counted.push(unit.id.as_str());
        let share = if stolen && steal_lands(state, player, unit, &mut taken) {
            w.allured_share
        } else {
            w.marked_share
        };
        worth += share * unit_worth_in(auras, unit, w, prices);
    }
    worth
}

/// R9517000: whether a steal of the enemy `unit` finds `thief` room, by the engine's rule (R15, R688, R3546003,
/// R7619009), as the board stands with the zones in `taken` gone; the zones it fills join them. With none it
/// destroys the unit (R4205000).
fn steal_lands(state: &GameState, thief: PlayerId, unit: &CardInstance, taken: &mut Vec<ZoneSlot>) -> bool {
    let Zone::Field { row, lane, .. } = unit.zone else {
        return false;
    };
    // R4599016: a carried unit crosses to the unit row; one standing in the backrow stays in it (R1081000).
    let row = if row == Row::Backrow && !is_standing_unit(state, unit) {
        Row::Units
    } else {
        row
    };
    let own = ZoneSlot {
        player: thief,
        row,
        lane,
    };
    let open = |slot: ZoneSlot| is_open(state, slot) && !taken.contains(&slot);
    let empty = |slot: ZoneSlot| takes_move(state, slot) && !in_hole(state, slot) && !taken.contains(&slot);
    let size = giga::size_of(unit);
    let filled = Some(own)
        .filter(|anchor| size.fits(*anchor, open))
        .or_else(|| size.first_anchor(thief, row, open))
        .or_else(|| size.first_anchor(thief, row, empty))
        .and_then(|anchor| size.slots(anchor));
    let Some(filled) = filled else {
        return false;
    };
    taken.extend(filled);
    true
}

/// B5 E27 (Classic #37 Last Hurrah): whether a delayed discard of `player`'s hand waits
/// (`DELAYED_DISCARD_HAND_HOOK`, run as its owner). Every delayed entry `redact` keeps is public (R185).
pub(crate) fn discards_hand(state: &GameState, player: PlayerId) -> bool {
    state
        .delayed
        .iter()
        .any(|entry| entry.owner == player && entry.resume.hook == DELAYED_DISCARD_HAND_HOOK)
}

/// R458, R9020000: what the rest-of-game effects `side` holds are worth: each `start_of_turn_effect` outside a
/// decision; else one firing (R9127000: its root price, or without one that
/// over `AI_HELD_EFFECT_FLAT_FIRINGS`) for each of the root's `stay_turns` still to come.
fn held_effects_worth(player: PlayerId, side: &PlayerState, w: &EvalWeights, prices: &Prices) -> f64 {
    let turns = prices.stay_turns.filter(|_| w.stay_turn_share != 0.0);
    side.mods
        .iter()
        .filter_map(|held| match &held.kind {
            ModifierKind::StartOfTurnEffect { resume, ran_turn, .. } => Some((resume, ran_turn.is_some())),
            _ => None,
        })
        .map(|(resume, ran)| match turns {
            Some(turns) => {
                let priced = prices
                    .held_effects
                    .iter()
                    .find(|entry| entry.is_for(player, resume));
                priced.map_or(w.start_of_turn_effect / AI_HELD_EFFECT_FLAT_FIRINGS, |entry| {
                    entry.price
                }) * held_firings(side, resume, ran, turns, w.stay_turn_share)
            }
            None => w.start_of_turn_effect,
        })
        .sum()
}

/// R9020000: the firings a held effect still has over the root's `turns`, each turn at `share` of the one
/// before. One that `ran` has had the first turn's: the reply plays it, so its result is on the board. S+ #82
/// fires at every other turn of its holder's (R5888000).
fn held_firings(side: &PlayerState, resume: &Resume, ran: bool, turns: i32, share: f64) -> f64 {
    let first = i32::from(ran);
    let Some(since) = alternate_turns(side, resume) else {
        return discounted_turns(turns, share) - discounted_turns(first, share);
    };
    // The holder's next turn is `since + 1` turns after the cast; it fires at the odd ones.
    let next = first + i32::from(since.rem_euclid(2) == 1);
    (next..turns).step_by(2).map(|k| share.powi(k)).sum()
}

/// R9020000: the turns `side` has started since it cast S+ #82, for its effect; `None` for any other.
fn alternate_turns(side: &PlayerState, resume: &Resume) -> Option<i64> {
    let started = Some(resume)
        .filter(|resume| identity_of(&resume.def_id) == AI_ALTERNATE_EFFECT)?
        .data
        .get(AI_ALTERNATE_EFFECT_START)?
        .as_i64()?;
    Some(i64::from(side.turns_started) - started)
}

/// R9021000: the cards `side`'s play watch over `def_ids` still brings, past the first it holds.
fn chain_worth(
    state: &GameState,
    side: &PlayerState,
    def_ids: &[String],
    w: &EvalWeights,
    turns: impl FnOnce() -> i32,
) -> f64 {
    let held = |def_id: &str| side.hand.iter().any(|card| identity_of(&card.def_id) == def_id);
    let Some(first) = def_ids.iter().position(|def_id| held(def_id)) else {
        return 0.0;
    };
    let last = def_ids.last().and_then(|listed| {
        AI_CHAIN_LAST_CARDS
            .iter()
            .find(|(before, _)| before == listed)
            .map(|(_, last)| *last)
    });
    let mut to_come = def_ids[first + 1..]
        .iter()
        .map(String::as_str)
        .chain(last)
        .filter(|def_id| !held(def_id))
        .filter_map(|def_id| find_def(Some(state), def_id))
        .peekable();
    if to_come.peek().is_none() {
        return 0.0;
    }
    let mut weight = 1.0;
    let mut worth = 0.0;
    for def in to_come.take(turns().max(0) as usize) {
        worth += weight * (w.hand_card + w.hand_per_cost * f64::from(query_cost(def)).min(w.hand_cost_cap));
        weight *= w.stay_turn_share;
    }
    worth
}

/// R7998002 to R7998004, R9021000, R9091000: `side`'s `never` player modifiers: Spell Damage and Lucky a
/// point each, infinite luck its fixed points, an own Disenchant watch (R1853002) its mean Credits, an own
/// play watch its `chain_worth`; each other kind 0 for the reason its arm gives.
#[deny(clippy::wildcard_enum_match_arm)]
fn lasting_mods_worth(
    state: &GameState,
    side: &PlayerState,
    own: bool,
    w: &EvalWeights,
    turns: impl Fn() -> i32,
) -> f64 {
    side.mods
        .iter()
        .filter(|held| matches!(held.expiry, ModifierExpiry::Never))
        .map(|held| match &held.kind {
            ModifierKind::SpellDamage { amount } => w.spell_damage * f64::from((*amount).max(0)),
            ModifierKind::PlayerLucky { amount } => w.keyword.lucky * f64::from(*amount),
            ModifierKind::InfiniteLuck => w.keyword.lucky * AI_INFINITE_LUCK_POINTS,
            ModifierKind::DisenchantWatch { resume, .. } if own => {
                let credits: Vec<f64> = AI_DISENCHANT_WATCH_CREDIT_KEYS
                    .iter()
                    .filter_map(|key| resume.data.get(*key).and_then(serde_json::Value::as_f64))
                    .collect();
                if credits.is_empty() {
                    return 0.0;
                }
                let mean = credits.iter().sum::<f64>() / credits.len() as f64;
                w.market_credit * mean * AI_DISENCHANT_WATCH_DISENCHANTS
            }
            ModifierKind::PlayWatch { def_ids, .. } if own => chain_worth(state, side, def_ids, w, &turns),
            // The enemy's: what they pay depends on its hidden hand (R185).
            ModifierKind::DisenchantWatch { .. } | ModifierKind::PlayWatch { .. } => 0.0,
            // Read in `lent_hand_worth`.
            ModifierKind::SummonWatch { .. }
            | ModifierKind::UnitsStats { .. }
            | ModifierKind::UnitsHaveKeyword { .. }
            | ModifierKind::CardsHaveKeyword { .. } => 0.0,
            // Read in `held_effects_worth`, `alt_win_worth`, `upkeep_crystals` and `hero_armor_of`.
            ModifierKind::StartOfTurnEffect { .. }
            | ModifierKind::AltWin { .. }
            | ModifierKind::MaxManaUpkeep { .. }
            | ModifierKind::HeroArmor { .. } => 0.0,
            // Lasting and unpriced: they pay on events or draws no static count foresees.
            ModifierKind::DeathWatch { .. }
            | ModifierKind::LaunchWatch { .. }
            | ModifierKind::CritWatch { .. }
            | ModifierKind::RadiantPlays
            | ModifierKind::FatigueImmune
            | ModifierKind::RadiantFirstPlays { .. } => 0.0,
            // Lasting and unpriced: the keyword they give has no weight.
            ModifierKind::HandHasKeyword { .. } | ModifierKind::GigaUnitsAndFieldSpells => 0.0,
            // No card makes these `never`: they end with a turn or once used.
            ModifierKind::CostDiscount { .. }
            | ModifierKind::EchoNextSpell { .. }
            | ModifierKind::RadiantFirstCheapCard { .. }
            | ModifierKind::ComboDraw { .. }
            | ModifierKind::QuickstrikerDamage
            | ModifierKind::RadiantNextPlay
            | ModifierKind::CostRule { .. }
            | ModifierKind::EnchantNextSpell { .. }
            | ModifierKind::ReplacePlays { .. }
            | ModifierKind::TurnEnds { .. }
            | ModifierKind::HealToDamage { .. }
            | ModifierKind::HeroFrozen { .. }
            | ModifierKind::LaneWatch { .. }
            | ModifierKind::HeroImmune
            | ModifierKind::UnitsImmune
            | ModifierKind::HealthPrice { .. }
            | ModifierKind::KeywordNextSpell { .. }
            | ModifierKind::RandomTargetsNextSpell
            | ModifierKind::StarshipLaunchCost { .. }
            | ModifierKind::UnitsAttack { .. }
            | ModifierKind::LuckyNextCard { .. } => 0.0,
        })
        .sum()
}

/// R9091000: the stats a summon watch sets each Unit to: FvH #4's, tuning included. `None` for a watch that
/// sets none (VG #190's Midas's Touch).
fn watch_sets(resume: &Resume) -> Option<i32> {
    let stats = resume.data.get(AI_SUMMON_WATCH_STATS_KEY)?.as_i64()?;
    i32::try_from(stats).ok()
}

/// R9091000: what `side`'s `never` modifiers that change every Unit it fields later add to the Units in its
/// own hand, at `face_uplift`'s share. A card `find_def` does not know (a placeholder) counts nothing.
fn lent_hand_worth(state: &GameState, side: &PlayerState, w: &EvalWeights) -> f64 {
    let lends: Vec<&ModifierKind> = side
        .mods
        .iter()
        .filter(|held| matches!(held.expiry, ModifierExpiry::Never))
        .map(|held| &held.kind)
        .filter(|kind| match kind {
            ModifierKind::SummonWatch { resume, .. } => watch_sets(resume).is_some(),
            ModifierKind::UnitsStats { .. }
            | ModifierKind::UnitsHaveKeyword { .. }
            | ModifierKind::CardsHaveKeyword { .. } => true,
            _ => false,
        })
        .collect();
    if lends.is_empty() || w.radiant_face_share == 0.0 {
        return 0.0;
    }
    let gains: f64 = side
        .hand
        .iter()
        .filter(|card| {
            find_def(Some(state), &card.def_id).is_some()
                && card_type_of_face(state, &card.def_id, card.radiant) == CardType::Unit
        })
        .map(|card| landing_gain(state, card, &lends, w))
        .sum();
    w.radiant_face_share * gains
}

/// R9091000: `face_worth` of the hand Unit `card` as it lands under all of `lends` less that of the face it
/// enters with, at its `landing_share`. As the engine applies them: none on an Immutable Unit (R5113000,
/// R4353000), nor a Spell's on one Immune to Spells; a set (R5237000, the last made has the last word)
/// replaces the stats, but not of a Unit landing Dormant; the lends go on top, but not on a Vanilla Unit.
fn landing_gain(state: &GameState, card: &CardInstance, lends: &[&ModifierKind], w: &EvalWeights) -> f64 {
    let own = card_keywords(state, card);
    if immutable_by(state, card, &own) {
        return 0.0;
    }
    let immune = has_keyword(&own, KeywordKind::ImmuneToSpells);
    let lent = |from_spell: &Option<bool>| !card.vanilla && !(immune && *from_spell == Some(true));
    let mut landed = card.clone();
    start_slumber_on_field(state, &mut landed, true);
    let mut set = None;
    let (mut attack, mut health) = (0, 0);
    let mut keywords = own.clone();
    for lend in lends {
        match lend {
            ModifierKind::SummonWatch { resume, .. } => {
                let spell = card_type_of_face(state, &resume.def_id, resume.radiant) == CardType::Spell;
                if landed.slumber.is_none() && !(immune && spell) {
                    set = watch_sets(resume).or(set);
                }
            }
            ModifierKind::UnitsHaveKeyword { keyword, from_spell }
            | ModifierKind::CardsHaveKeyword { keyword, from_spell }
                if lent(from_spell) =>
            {
                // §6.1: held once, unless its kind sums.
                let kind = keyword.kind();
                if sums_across_sources(kind)
                    || kind == KeywordKind::SpellDamage
                    || !has_keyword(&keywords, kind)
                {
                    keywords.push(keyword.clone());
                }
            }
            ModifierKind::UnitsStats {
                attack: more_attack,
                health: more_health,
                tags,
                from_spell,
            } if lent(from_spell)
                && tags.as_ref().is_none_or(|wanted| {
                    let held = tags_of(state, card);
                    wanted.iter().any(|tag| held.contains(tag))
                }) =>
            {
                attack += more_attack;
                health += more_health;
            }
            _ => {}
        }
    }
    let stats = stats_with_buffs(state, card);
    let (base_attack, base_health) = set.map_or((stats.attack, stats.max_health), |set| (set, set));
    let landing = face_worth(base_attack + attack, base_health + health, &keywords, w);
    (landing - face_worth(stats.attack, stats.max_health, &own, w)) * landing_share(state, card, w)
}

/// R7999000, R7767006, R7319000: while `side` holds a `maxManaUpkeep` modifier, the crystals its next
/// `turns` refreshes' maxima (the turns the decision's root expects the game to run on, `Prices::stay_turns`,
/// else `expected_turns_left` on the state) stand above (signed) the maxima its count alone would give: its
/// crystal count from public counts (turns started plus moved crystals, never the handicap's, R180), growing
/// `CRYSTALS_PER_TURN` a turn to `MAX_MANA` plus its cap raise, plus crystals stolen past the cap, against
/// that plus its lasting offset (`mana.perm_mod`, which Payday Loan's set makes) less the upkeep paid by
/// then, each maximum floored at 0 as `max_mana_for` floors it. The count is never the maximum less
/// `perm_mod`: once the upkeep drains the maximum to its floor, `perm_mod` keeps falling below it and that
/// difference would overstate the count. Each modifier pays at the side's turn ends, so by the side's
/// t-th coming refresh it has paid t times while it is the side's turn, once fewer otherwise or when made
/// during this turn's end (`fromTurn`). 0 with no upkeep held: `lasting_crystals` reads that side.
/// `turns` is asked only of a side that holds one (#8928).
fn upkeep_crystals(
    state: &GameState,
    player: PlayerId,
    side: &PlayerState,
    turns: impl FnOnce() -> i32,
) -> i32 {
    let owing: Vec<(i32, bool)> = side
        .mods
        .iter()
        .filter_map(|held| match held.kind {
            ModifierKind::MaxManaUpkeep {
                amount, from_turn, ..
            } if amount > 0 => Some((amount, state.active == player && from_turn != Some(state.turn))),
            _ => None,
        })
        .collect();
    if owing.is_empty() {
        return 0;
    }
    let stolen = stolen_mana_crystals_of(side);
    let count = side.turns_started + side.mana_crystals.unwrap_or(0);
    let cap = MAX_MANA + side.mana_cap_bonus.unwrap_or(0);
    // R8566015: once growth stops, each turn's start takes back the crystal it gives (through `perm_mod`).
    let stopped = jackioh_engine::mana::mana_growth_stopped(side);
    let now = count.min(cap) + stolen;
    (1..=turns())
        .map(|ahead| {
            let under_cap = (count + ahead * CRYSTALS_PER_TURN).min(cap) + stolen;
            let taken_back = if stopped { under_cap - now } else { 0 };
            let paid: i32 = owing
                .iter()
                .map(|&(amount, pays_now)| amount * if pays_now { ahead } else { ahead - 1 })
                .sum();
            (under_cap + side.mana.perm_mod - taken_back - paid).max(0) - under_cap.max(0)
        })
        .sum()
}

/// R9019000, R7319000: the crystals `side`'s next `turns` refreshes' maxima stand above (signed) those its
/// turns started alone would give, each refresh's at `share` of the one before: crystals moved or stolen
/// (R1854003, R4331001), a raised cap (R5237003) and `perm_mod`, each maximum floored at 0 as `max_mana_for`
/// floors it. Public counts only, never the handicap's bonus or cap (R180). `None` where none of the four is
/// set, and where the side holds a max mana upkeep, which `upkeep_crystals` reads.
fn lasting_crystals(side: &PlayerState, turns: i32, share: f64) -> Option<f64> {
    let moved = side.mana_crystals.unwrap_or(0);
    let raised = side.mana_cap_bonus.unwrap_or(0);
    let past_the_cap = stolen_mana_crystals_of(side) + side.mana.perm_mod;
    if (moved, raised, stolen_mana_crystals_of(side), side.mana.perm_mod) == (0, 0, 0, 0)
        || side
            .mods
            .iter()
            .any(|held| matches!(held.kind, ModifierKind::MaxManaUpkeep { amount, .. } if amount > 0))
    {
        return None;
    }
    let mut total = 0.0;
    let mut weight = 1.0;
    for ahead in 1..=turns {
        let started = side.turns_started + ahead * CRYSTALS_PER_TURN;
        let with = ((started + moved).min(MAX_MANA + raised) + past_the_cap).max(0);
        total += weight * f64::from(with - started.min(MAX_MANA));
        weight *= share;
    }
    Some(total)
}

/// R848, R849: `player`'s progress toward a held alternative win in [0, 1]: `condition_met`'s measure (hero
/// health, graveyard count, `board_totals`' lesser acting-Unit total) over the threshold (met at ≤ 0).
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

/// R848, R169: `alt_win` × the squared progress of `player`'s closest held alternative win (any one met
/// wins). Conditions and progress are public (badges): it counts for the holder and against its enemy.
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

/// R7054000: whether a held alternative win's shortfall is above 0 and within `player`'s next turn's
/// reach (`alt_win_reach_*` × `next_turn_crystals`), from public counts only (R185, R169).
fn alt_win_in_reach(state: &GameState, player: PlayerId, w: &EvalWeights) -> bool {
    let side = &state.players[player];
    side.mods.iter().any(|held| {
        let ModifierKind::AltWin { condition, threshold } = held.kind else {
            return false;
        };
        let crystals = f64::from(next_turn_crystals(side));
        let (now, reach) = match condition {
            AltWinCondition::Health => (side.hero.health, w.alt_win_reach_health * crystals),
            AltWinCondition::Graveyard => (
                side.graveyard.len() as i32,
                (w.alt_win_reach_cards * crystals).min(side.hand.len() as f64),
            ),
            AltWinCondition::Board => {
                let (attack, health) = board_totals(state, player);
                (attack.min(health), w.alt_win_reach_board * crystals)
            }
        };
        let shortfall = threshold - now;
        shortfall > 0 && f64::from(shortfall) <= reach
    })
}

/// §3.2, R13: the cards dormant under `player`'s Stack piles: the seat's own unit piles card by card at
/// `dormant_share` of `unit_worth`, every other at `dormant_card` (the enemy's unit piles and every backrow
/// pile, counted but not valued card by card, R3695001).
fn dormant_worth(
    auras: &AuraTable<'_>,
    player: PlayerId,
    seat: PlayerId,
    w: &EvalWeights,
    prices: &Prices,
) -> f64 {
    let state = auras.state();
    let side = &state.players[player];
    // R10343020: a Two-Man rear acts.
    let beneath = side
        .units
        .iter()
        .flatten()
        .flat_map(|pile| &pile[acting_in(pile).len()..]);
    let piles = side.backrow_piles.iter().flatten();
    let buried = piles
        .map(|pile| pile.len() - rears_among(pile).len())
        .sum::<usize>();
    let units = if player != seat {
        beneath.count() as f64 * w.dormant_card
    } else if w.dormant_share != 0.0 {
        beneath
            .map(|card| w.dormant_share * unit_worth_in(auras, card, w, prices))
            .sum::<f64>()
    } else {
        0.0
    };
    units + buried as f64 * w.dormant_card
}

/// R2380000: a Dormant card's share of its awake worth: `slumber_turn_share` per countdown turn left, or
/// `slumber_waiting_share` when it waits for an effect.
fn slumber_share(slumber: &Slumber, w: &EvalWeights) -> f64 {
    match slumber.turns {
        Some(turns) => w.slumber_turn_share.powi(turns.max(0)),
        None => w.slumber_waiting_share,
    }
}

/// R2380000: a Dormant card on the field (§6.1, R1839000): the awake card's `unit_worth` plus `awaken` of its
/// wake trigger (R3064000), at `slumber_share`. Status and countdown are public (R185): enemies price alike.
fn slumber_worth(
    auras: &AuraTable<'_>,
    unit: &CardInstance,
    slumber: &Slumber,
    w: &EvalWeights,
    prices: &Prices,
) -> f64 {
    let state = auras.state();
    let share = slumber_share(slumber, w);
    if share == 0.0 {
        return 0.0;
    }
    let mut awake = unit.clone();
    awake.slumber = None;
    // R3575404: the waking use was priced on the sleeper; the awake copy's `unit_worth` counts its own
    // Activate inside the share, so the rest of the sleeper's is put back (all of it for a Dormant Starship,
    // whose launch the awake copy lacks, R4799003).
    let waking = if acts_to_awaken(state, unit) {
        let kept = share * activation_price(state, &awake, w, prices);
        brittle_share(unit, w) * w.activation * (activation_price(state, unit, w, prices) - kept)
    } else {
        0.0
    };
    share * (unit_worth_in(auras, &awake, w, prices) + w.awaken * awaken_price(state, unit, w, prices))
        + w.turn_hook * yard_price(state, unit, w, prices)
        + waking
}

/// R3575402: one turn start's fuse (`yard_probe`) by `prices` while the shipyard lies Dormant as a Starship.
/// `turn_hook_price` never counts it (no hook, no granted End of turn, R5436000); it fuses while asleep, so
/// `slumber_worth` adds it outside the share, `yard_fuses` times, one fewer for a hooked hull, whose hook
/// prices the next (R5868000). 0 with no entry or a zero `turn_hook` weight.
fn yard_price(state: &GameState, unit: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    if w.turn_hook == 0.0 || !yard_fires(state, unit) {
        return 0.0;
    }
    let read_as_hook = if has_turn_hook(state, unit) { 1.0 } else { 0.0 };
    let fuses = yard_fuses(unit, w) - read_as_hook;
    priced_entry(state, prices, &prices.turn_hooks, unit).map_or(0.0, |entry| fuses * entry.price)
}

/// R5868000: the fuses still to come before `yard_launch_pieces`, at least one.
fn yard_fuses(unit: &CardInstance, w: &EvalWeights) -> f64 {
    let held = starship_pieces_of(unit).len() as f64;
    (w.yard_launch_pieces - held).max(1.0)
}

/// R3822000: the life `player`'s hero loses to its Burn and Toxic, and to the turn-start draws its deck will
/// not cover (R9738000, `coming_empty_draws`), over the next `AI_AFFLICTION_TICKS` turn starts: a tick pierces
/// (R3540001, R7203000), a fatigue hit meets the Armor and wears it (R5183000). At most all but 1 life, since
/// the reply plays out a killing hit; 0 at a zero `hero_affliction`. Pools as in `afflicted` (R4064000).
fn coming_hero_ticks(state: &GameState, player: PlayerId, w: &EvalWeights) -> i32 {
    hero_ticks(
        state,
        player,
        hero_burn_of(state, player),
        hero_toxic_of(state, player),
        w,
    )
}

/// `coming_hero_ticks` with `burn` and `toxic` in place of the hero's counters.
fn hero_ticks(state: &GameState, player: PlayerId, burn: i32, toxic: i32, w: &EvalWeights) -> i32 {
    let life = effective_life(state, player);
    if w.hero_affliction == 0.0 || life <= 1 {
        return 0;
    }
    let empty_draws = coming_empty_draws(state, player);
    if burn == 0 && toxic == 0 && empty_draws.is_none() {
        return 0;
    }
    let steps = HeroHitSteps::of(state, player);
    let pool = refilled_pool(state, player, w);
    let mut fatigue = state.players[player].fatigue_count;
    let mut worn: i32 = 0;
    let mut taken: i32 = 0;
    for (tick, drawn_empty) in (1..=AI_AFFLICTION_TICKS).zip(empty_draws.unwrap_or_default()) {
        let burning = burning_at(burn, tick);
        let mut left = pool;
        if burning > 0 {
            let hit = steps.wearing(burning, true, &mut worn);
            taken = taken.saturating_add(soaked(&mut left, hit));
        }
        if toxic > 0 {
            let hit = steps.wearing(toxic, true, &mut worn);
            taken = taken.saturating_add(soaked(&mut left, hit));
        }
        // §2.2: the draw follows the turn start's ticks, against what they left of the pools.
        for _ in 0..drawn_empty {
            fatigue = fatigue.saturating_add(1);
            let hit = steps.wearing(FATIGUE_DAMAGE(fatigue), false, &mut worn);
            taken = taken.saturating_add(soaked(&mut left, hit));
        }
    }
    taken.min(life - 1)
}

/// R9738000: the fatigue draws (§2.4) of each of `player`'s next `AI_AFFLICTION_TICKS` turn starts, as
/// `draw::draw_one` makes them from the deck as it stands: the seat's own turn draws (R183, R3582000) within a
/// draw limit (R457), S+ #30's first draw of a turn leaving a deck that holds a card as it is (R3553002).
/// `None` when no such draw hurts: the deck outlasts them (asked first, so a full deck costs a length check),
/// a skirmish, which draws nothing (R9249020), fatigue immunity (R4353020), or a face-up Core #75 Infinite
/// Reserves.
fn coming_empty_draws(state: &GameState, player: PlayerId) -> Option<[i32; AI_AFFLICTION_TICKS as usize]> {
    let side = &state.players[player];
    let handicap = handicap_of(side);
    let per_turn = DRAWS_PER_TURN + handicap.extra_draws_per_turn;
    let mut deck = side.library.len() as i32;
    if deck >= per_turn * AI_AFFLICTION_TICKS
        || is_skirmish(state)
        || fatigue_immune(state, player)
        || backrow_declares(state, player, |flags| flags.infinite_reserves)
    {
        return None;
    }
    let per_turn = draw_limit_of(state, player).map_or(per_turn, |limit| per_turn.min(limit));
    let warhero = backrow_declares(state, player, |flags| flags.warhero_draws);
    let every = handicap
        .draw_every
        .unwrap_or(DRAW_EVERY_TURN)
        .max(DRAW_EVERY_TURN);
    let mut empty = [0; AI_AFFLICTION_TICKS as usize];
    for (turn, drawn_empty) in (side.turns_started + 1..).zip(empty.iter_mut()) {
        if turn % every != 0 {
            continue;
        }
        let from_deck = if warhero && deck > 0 {
            (per_turn - 1).max(0)
        } else {
            per_turn
        };
        *drawn_empty = (from_deck - deck).max(0);
        deck = (deck - from_deck).max(0);
    }
    empty.iter().any(|draws| *draws > 0).then_some(empty)
}

/// Whether a card in `player`'s backrow has the picked flag in force, where `draw::draw_one` looks for the
/// two that change a draw: a face-down or Dormant card's text sleeps (R1487000).
fn backrow_declares(state: &GameState, player: PlayerId, pick: fn(&StaticFlags) -> Option<bool>) -> bool {
    slots_of(player, Row::Backrow)
        .into_iter()
        .filter_map(|slot| card_at(state, slot))
        .any(|card| !lasting_text_off(state, card) && pick(&flags_of(state, card)) == Some(true))
}

/// R5229000: the extra life `more_burn` Burn and `more_toxic` Toxic on `player`'s hero take over the coming
/// ticks: what a hit's riders cost a hero it leaves standing (§4.4 step 7).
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

/// R4064001: the extra life `amount` more `kind` on `player`'s hero takes over the coming ticks: what a hit
/// that Burns or is Toxic instead costs a hero.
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

/// R4064000: what `player`'s damage pools, refilled first (R3540001), soak of one turn start's ticks; 0
/// without `w.pool_and_conversion_read`.
fn refilled_pool(state: &GameState, player: PlayerId, w: &EvalWeights) -> i32 {
    if w.pool_and_conversion_read {
        damage_pool_of(state, player, true)
    } else {
        0
    }
}

/// R4064000: `hit` less what pools with `left` to soak take, taken off `left` (§4.4 step 3b).
fn soaked(left: &mut i32, hit: i32) -> i32 {
    let take = hit.min(*left).max(0);
    *left -= take;
    hit - take
}

/// §4.4 steps 2 to 3b for `by`'s strike of `hit` on `me`: less `armor` unless it pierces (R346), within
/// `me`'s own cap (R2179005), less what `pool` soaks of it (R4064000). `by_keywords` are `by`'s, through the
/// layers.
fn struck(
    state: &GameState,
    me: &CardInstance,
    armor: i32,
    by: &CardInstance,
    by_keywords: &[Keyword],
    hit: i32,
    mut pool: i32,
) -> i32 {
    let dealt = if strike_pierces_in(state, by, by_keywords) {
        hit
    } else {
        (hit - armor).max(0)
    };
    soaked(
        &mut pool,
        unit_damage_cap(state, me).map_or(dealt, |cap| dealt.min(cap)),
    )
}

/// A hero's side of the ledger: its concave life (R964000) and armor, less `hero_affliction` of what `ticks`
/// costs on that curve (R3822000).
fn hero_side(state: &GameState, player: PlayerId, ticks: i32, w: &EvalWeights) -> f64 {
    let life = effective_life(state, player);
    let start = starting_life(state, player);
    let side = hero_value(life, start, w) + w.hero_armor * f64::from(hero_armor_of(state, player));
    if ticks == 0 {
        return side;
    }
    side - w.hero_affliction * (hero_value(life, start, w) - hero_value(life - ticks, start, w))
}

/// R5455000: what marks written on `side`'s library cards would add in hand: per card differing from its
/// `knownAs` record (R311) by an unrecorded Radiant face or a nonzero `costMod`, its `hand_card_value` less
/// that of the record's face with no `costMod`. A card with no record (never shown to its owner, R312, or a
/// placeholder) is skipped; at the root none differs, as `redact` rebuilds each (R2691000). R7320001: a
/// `costOverride` is such a mark too (FvH #3 KY's Pocket Galaxy's deck), the record holding none.
fn library_marks_worth(state: &GameState, side: &PlayerState, w: &EvalWeights) -> f64 {
    let mut worth = 0.0;
    for card in &side.library {
        let Some(known) = &card.known_as else {
            continue;
        };
        if card.radiant == known.radiant && card.cost_mod == 0 && override_of(card).is_none() {
            continue;
        }
        worth += hand_card_value(state, card, w) - hand_card_value(state, &as_recorded(card, known), w);
    }
    worth
}

/// R5455000: library card `card` on its record's face with no cost mark.
fn as_recorded(card: &CardInstance, known: &KnownAs) -> CardInstance {
    let mut recorded = card.clone();
    recorded.radiant = known.radiant;
    recorded.cost_mod = 0;
    recorded.cost_override = None;
    recorded.embiggen_cost_override = None;
    recorded
}

/// R9090000: the mean `hand_card_value` of `seat`'s library cards as recorded; 0 with none shown.
fn draw_worth(state: &GameState, seat: PlayerId, w: &EvalWeights) -> f64 {
    let worths: Vec<f64> = state.players[seat]
        .library
        .iter()
        .filter_map(|card| {
            Some(hand_card_value(
                state,
                &as_recorded(card, card.known_as.as_ref()?),
                w,
            ))
        })
        .collect();
    worths.iter().sum::<f64>() / worths.len().max(1) as f64
}

/// R9090000: what the cards made since the root in its seat's library are worth, at the chance each is drawn
/// (the root's draws over the library's size). A card is worth its record's `hand_card_value` (its marks are
/// `library_marks_worth`'s) past `draw_worth`, never below 0, as it adds no draw but takes another card's; a
/// Cast on draw card, which draws again (§6.2), the whole of it, and an `AI_HARMFUL_DRAWS` card 0. Equal
/// copies are priced once; `None` with no new card, so such a position scores to the bit as before.
fn library_created_worth(state: &GameState, root: &CreatedSince, w: &EvalWeights) -> Option<f64> {
    let mut kinds: Vec<(CardInstance, usize)> = Vec::new();
    for card in root.cards(state) {
        if AI_HARMFUL_DRAWS.contains(&identity_of(&card.def_id)) {
            continue;
        }
        let Some(known) = &card.known_as else {
            continue;
        };
        let mut recorded = as_recorded(card, known);
        recorded.id.clear();
        match kinds.iter_mut().find(|(kind, _)| *kind == recorded) {
            Some((_, copies)) => *copies += 1,
            None => kinds.push((recorded, 1)),
        }
    }
    if kinds.is_empty() {
        return None;
    }
    let worth: f64 = kinds
        .iter()
        .map(|(card, copies)| {
            let displaced = if casts_on_draw(state, card) {
                0.0
            } else {
                root.draw_worth
            };
            *copies as f64 * (hand_card_value(state, card, w) - displaced).max(0.0)
        })
        .sum();
    let size = state.players[root.seat].library.len() as f64;
    Some(worth * (root.draws / size).min(1.0))
}

/// Everything on one side but the hero: board and dormant piles, bank, coming refreshes, misfires on its next
/// Spells (R5246000), backrow (an enemy face-down card by shown cost, a standing Unit never, R2490000), the
/// infinite mana its field will give (R5413000), hand (an enemy's by size at `opponent_hand_cost`, less its
/// Nerfs, R5246000; with `seen_hand_read` its seen cards by face, R7599000),
/// graveyard plays and library (size, plus the seat's own marks, R5455000, and the cards the line shuffled in,
/// R9090000).
fn material(
    auras: &AuraTable<'_>,
    player: PlayerId,
    seat: PlayerId,
    w: &EvalWeights,
    prices: &Prices,
) -> f64 {
    let state = auras.state();
    let side = &state.players[player];
    let mut value = 0.0;
    // R10343020: a Two-Man rear acts, so it is worth all it is.
    let units = units_on_field_of(state, player)
        .into_iter()
        .chain(rear_units_of(state, player));
    for unit in units {
        value += match &unit.slumber {
            None => unit_worth_in(auras, unit, w, prices),
            Some(slumber) => slumber_worth(auras, unit, slumber, w, prices),
        };
    }
    value += dormant_worth(auras, player, seat, w, prices);
    // R7980000: the hits its Units survive under its hit cap.
    if w.hit_cap_hit != 0.0 {
        value += w.hit_cap_hit * f64::from(crate::defense_items::capped_hits_in(auras, player));
    }

    // R1224: a debt is coming turns' mana spent early, so it counts against the side that owes it.
    value -= w.owed_mana * f64::from(owed_mana_of(state, player));
    value += coming_refreshes(state, seat, player, side, w);
    // R5246000: each misfire waiting on the side's next Spell, outside `coming_refreshes`, so a reply that
    // spends one keeps no credit (`replied_score`): its play drew the random targets.
    if w.random_targets != 0.0 {
        value -= w.random_targets * f64::from(coming_random_targets(state, side));
    }
    // Banked public state (R185): Jade steps (R962), extra turns (R846), marked units (R437).
    value += w.jade_step * f64::from(jade_steps(side.jade.unwrap_or(0)));
    value += w.extra_turn * f64::from(side.extra_turns.unwrap_or(0));
    // R1855003: misses its Scanning Probes banked; own side only, as a miss is silent.
    if player == seat {
        value += w.anomaly_miss * f64::from(side.anomaly_misses.unwrap_or(0));
        // Its Credits at Marketplace buying power (R1853002), so a Resource's quote (R2250001) and a buy's
        // price count.
        value += w.market_credit * f64::from(side.market_credits.unwrap_or(0));
    }
    if w.marked_share != 0.0 || w.allured_share != 0.0 {
        value += marked_enemy_worth(auras, player, w, prices);
    }
    // Its public player modifiers (R169): rest-of-game effects (R458) and closest alt win (R848).
    value += held_effects_worth(player, side, w, prices);
    value += alt_win_worth(state, player, w);
    let turns = || prices.stay_turns.unwrap_or_else(|| expected_turns_left_in(auras));
    if w.lasting_player_mods_read {
        value += lasting_mods_worth(state, side, player == seat, w, turns);
        // R9091000, R185: never the enemy's, whose hand is hidden.
        if player == seat {
            value += lent_hand_worth(state, side, w);
        }
    }
    // R7999000: a held max mana upkeep (VG #190's Payday Loan) against the maxima its count alone gives.
    if w.max_mana_upkeep != 0.0 {
        value += w.max_mana_upkeep * f64::from(upkeep_crystals(state, player, side, turns));
    }
    if w.deal_taken != 0.0 {
        value += w.deal_taken * f64::from(deals_taken(side));
    }
    // R9019000: every other lasting change to its maximum, one refresh of it outside a decision, as R7319000
    // counts a Field Spell. Outside `coming_refreshes`: a reply spends none of it.
    if w.lasting_max_mana != 0.0
        && let Some(crystals) = lasting_crystals(side, prices.stay_turns.unwrap_or(1), w.stay_turn_share)
    {
        value += w.lasting_max_mana * crystals;
    }
    // R9571000: the opponent's Locks that last, over the same turns. Outside `coming_refreshes`: they still
    // stand after a reply. The seat's own are never read (R5353000).
    if player != seat && w.enemy_lasting_lock != 0.0 {
        let shut = lasting_locks(state, player);
        if shut != 0.0 {
            let turns = discounted_turns(prices.stay_turns.unwrap_or(1), w.stay_turn_share);
            value -= w.enemy_lasting_lock * w.next_turn_mana * shut * turns;
        }
    }
    // R1225: on its controller's turn an unused base-face Jlarna is tributed at end of turn: worth nothing.
    let lapsing: Vec<String> = if state.active == player {
        credit_lapsing(state, player)
    } else {
        Vec::new()
    };

    for card in side.backrow.iter().flatten() {
        // R2490000: a Unit standing in the backrow is priced once, by the unit walk (R1081000).
        if w.standing_unit_priced_once && is_standing_unit(state, card) {
            continue;
        }
        if lapsing.iter().any(|id| id == &card.id) {
            continue;
        }
        let def = find_def(Some(state), &card.def_id);
        match def {
            Some(def) if readable_by(state, card, seat) => {
                // R4154402: a card a Living Bomb dooms keeps the smaller of Brittle 1's and its own share.
                let kept = brittle_share(card, w).min(plague_share(state, card, w));
                value += kept * (w.backrow_base + w.backrow_per_cost * f64::from(query_cost(def)));
                // R2477000, R2565000: one firing of its turn hooks; either side's, as the seat can read it.
                // R7319000: a card that stays fires once each turn it stays.
                let hooks = stay_hook_value(state, card, w, prices);
                if hooks != 0.0 {
                    value += w.turn_hook * hooks;
                }
                // R2687000: its Death, outside the Brittle share as a unit's (R2424000): a crumble destroys.
                value += w.death * death_price(state, card, w, prices);
                // R2603000, R2564000: its Activate inside the Brittle share; R7319000: each turn it stays
                // that its cooldown lets it be used (R9458000).
                let uses = activation_price(state, card, w, prices);
                if uses != 0.0 {
                    value += kept * w.activation * uses * stay_uses(state, card, w, prices);
                }
                // R7404000: what a Field Spell answering its controller's plays gives the turn's first, each turn
                // it stays (R7319000).
                let plays = play_trigger_price(state, card, w, prices);
                if plays != 0.0 {
                    value += w.trigger * plays * stay_firings(state, card, w, prices);
                }
                // R7322000: one reveal of the seat's own face-down Trap, at its chance, inside the Brittle share.
                value += kept * trap_reveal_worth(state, seat, card, w, prices);
                // B3.1: a Unit in waiting (`unit_worth` brings its own Brittle share), with stats (R2280000).
                if w.animated_share != 0.0 && animated_with_stats(state, card).is_some() {
                    value += w.animated_share * unit_worth_in(auras, card, w, prices);
                } else {
                    // R7983000: its Spell Damage, inside its Brittle share.
                    if w.spell_damage != 0.0 {
                        value += kept * w.spell_damage * f64::from(backrow_spell_damage(state, card));
                    }
                    if answers_from_backrow(state, card, seat) {
                        // R7471000: what its text answers, once (not per stay turn), unless `unit_worth` read it.
                        value += kept * w.trigger * trigger_price(state, card, w, prices);
                    }
                }
                // §10.1, R27/R62: a grade counter's banked steps; on the controller's turn a rise this turn's
                // plays arm counts as banked (`grade_rises`), so the beam prefers lines that set it off.
                if card.counters.grade.is_some() {
                    let grade = subsystems::grade_of(card);
                    if !subsystems::is_terminal_grade(grade) {
                        let armed = card.controller == state.active && subsystems::grade_rises(state, card);
                        value += w.grade_counter * f64::from(grade - FIRST_GRADE + i32::from(armed));
                    }
                }
            }
            // A card the seat cannot read counts alike whatever cost it shows (R4702003), and more for each
            // turn of the seat's it has stood (R8571000).
            _ => value += w.enemy_face_down + standing_face_down(state, card, seat, w),
        }
    }
    // R9126000: how far its open quests have come, by what their rewards give.
    if w.quest != 0.0 {
        value += w.quest * quests_worth(state, player, seat, w, prices);
    }
    // R5413000: the infinite mana a card on the side's field will give it.
    if w.infinite_mana != 0.0 {
        value += w.infinite_mana * infinite_mana_worth(state, player, seat, w, prices);
    }

    let doomed = discards_hand(state, player);
    if player == seat {
        for card in &side.hand {
            value += own_hand_card_value(state, seat, card, doomed, w);
        }
        // R3951100: the verdict the seat's next face-up play would get.
        if w.feng_shui_outlook != 0.0 {
            value += w.feng_shui_outlook * feng_shui_outlook(state, seat, w);
        }
    } else {
        let mut hidden = 0_usize;
        let mut seen_value = 0.0;
        // R5246000: each open Nerf on an enemy hand card, in the hand's doomed share; `redact` drops hidden
        // cards' Nerfs, so only a line's own and a readable card's count (R185).
        let mut nerfs = 0;
        for card in &side.hand {
            if w.enemy_hand_nerf != 0.0 {
                nerfs += hand_nerfs(state, card);
            }
            if !seen_in_enemy_hand(state, card, seat, w) {
                hidden += 1;
                continue;
            }
            seen_value += doomed_hand_card_value(state, card, doomed, 0, w);
            // Its face already prices a dearer crystal (`hand_cost_delta`), so that Nerf counts once.
            if w.enemy_hand_nerf != 0.0 {
                nerfs -= cost_shift(state, card).max(0);
            }
        }
        // Hidden cards by count, so a hand with none seen scores to the last bit as it did flat.
        let mut unseen = hidden as f64 * (w.hand_card + w.hand_per_cost * w.opponent_hand_cost);
        if w.enemy_hand_nerf != 0.0 {
            unseen -= w.enemy_hand_nerf * f64::from(nerfs);
        }
        value += if doomed {
            (1.0 - w.doomed_hand_discount) * unseen
        } else {
            unseen
        };
        value += seen_value;
    }
    // R454, R65: a card its owner may still play from this graveyard is one more play, at
    // `graveyard_playable` of its hand price; public (R185), so the enemy's counts too, alike in every world.
    if w.graveyard_playable != 0.0 {
        for card in playable_in_graveyard(auras, player) {
            value += w.graveyard_playable * hand_card_value(state, card, w);
        }
    }
    // R5455000: a line's marks on the seat's own library, never the hidden enemy one's.
    if player == seat && w.library_marks != 0.0 {
        value += w.library_marks * library_marks_worth(state, side, w);
    }
    // R9090000: the good cards a line shuffled into the deciding seat's own library.
    if player == seat
        && w.library_created != 0.0
        && let Some(root) = prices.created_since.as_ref().filter(|root| root.seat == seat)
        && let Some(worth) = library_created_worth(state, root, w)
    {
        value += w.library_created * worth;
    }

    value + w.library_card * (side.library.len() as f64).min(w.library_comfort)
}

/// R7983000: a backrow card's Spell Damage while its text acts, as the engine sums it (§4.4 step 0).
fn backrow_spell_damage(state: &GameState, card: &CardInstance) -> i32 {
    if lasting_text_off(state, card) {
        return 0;
    }
    card_keywords(state, card)
        .iter()
        .map(|keyword| match keyword {
            Keyword::SpellDamage { n } => *n,
            _ => 0,
        })
        .sum()
}

/// Whether `seat` has seen enemy hand card `card` (R7599000) and `w` reads it by its face.
fn seen_in_enemy_hand(state: &GameState, card: &CardInstance, seat: PlayerId, w: &EvalWeights) -> bool {
    w.seen_hand_read && hand_card_revealed_to(state, card, seat)
}

/// R5413000: the crystals an infinite-mana card frees `player`: its hand's cost above its maximum mana, at
/// least `AI_INFINITE_MANA_MIN_FREED`: the seat's own card by card (X costs 0, an infinite-mana card none),
/// an enemy's seen cards (`seen_in_enemy_hand`) alike, its others by size at `opponent_hand_cost` (R185).
pub fn infinite_mana_freed(state: &GameState, player: PlayerId, seat: PlayerId, w: &EvalWeights) -> f64 {
    let side = &state.players[player];
    let mut hidden = 0_usize;
    let mut shown = 0.0;
    for card in &side.hand {
        if player != seat && !seen_in_enemy_hand(state, card, seat, w) {
            hidden += 1;
        } else if flags_of(state, card).infinite_mana != Some(true) {
            shown += f64::from(own_cost(state, card).unwrap_or(0).max(0));
        }
    }
    let cost = shown + hidden as f64 * w.opponent_hand_cost;
    (cost - f64::from(side.mana.max)).max(AI_INFINITE_MANA_MIN_FREED)
}

/// R5413000: the infinite mana `player`'s field will give, before its weight: the crystals freed (the root's
/// reading in `prices`, else `infinite_mana_freed`) at `next_turn_mana`, times the nearness of each unit or
/// readable backrow card whose flags (a fused card's count) hold `infinite_mana`: 1 awake, else R2380000's
/// shares (`slumber_share`). A face-down card's text sleeps (R1487000).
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

pub fn face_threat(state: &GameState, attacker: PlayerId) -> i32 {
    face_threat_with(state, attacker, &AI_EVAL)
}

/// The face damage `attacker`'s board could deal the other hero next turn, read at the end of the turn under
/// way: units with attack > 0 that may swing (`can_swing`; with `w.deft_defense_attacks` a Deft one in
/// Defense Position too, R49), ascending by attack, Taunts soaking the attackers they bind
/// (`damage_past_taunts_with`, its reads gated as its doc says), the rest through
/// `subsystems::projected_hero_damage` (armor, which a Pierce hit skips, R346, and the Anti-oneshot cap;
/// worn by earlier hits with `w.armor_wear_read`, R5228000), summed. Each read below needs its flag:
/// `w.gauntlet_bars_face_attacks`: an attack barred from the hero lands nothing past the Taunts (R1849005).
/// `w.brittle_crumbles_before_swing` (R3793000), `w.affliction_kills_before_swing` (R4065000): a unit its own
/// Brittle, or Burn and Toxic, tick destroys first counts none. `w.static_attack_flags_read`: one that can
/// only attack the Unit across lands nothing on a hero (R3550001). `w.pool_and_conversion_read`: each hit
/// meets §4.4 steps 3a and 3b, pools read as they will stand (R4064000, R4064001).
/// `w.strike_back_survival_read` (R4402000): an attacker a Taunt's strike back destroys swings no more.
/// `w.splash_trample_read` (R4805000): a Cleave splash lands on each unit it strikes, a Trample excess on the
/// hero. `w.kept_sick_read`: a unit its own text keeps summoning sick lands nothing on a hero without Charge
/// (R5745000). `w.animating_attackers_read`: `animating_attackers` count too (R9319000). A Flail unit lands
/// one swing on a hero (`hero_swings`, R8389002), by any weights.
pub fn face_threat_with(state: &GameState, attacker: PlayerId, w: &EvalWeights) -> i32 {
    face_threat_from(&AuraTable::with_units(state), attacker, w, false)
}

/// R8389002: how many of `unit`'s `swings` may reach a hero: one where an attack on a hero ends its attacks
/// (VG #69's Devastation Flail), else all.
pub(crate) fn hero_swings(unit: &CardInstance, swings: i32) -> i32 {
    if unit.attack_ramp.and_then(|ramp| ramp.ends_on_hero) == Some(true) {
        swings.min(1)
    } else {
        swings
    }
}

/// R8389001: whether `unit` may attack no hero this turn (VG #69's Iron Mandate rotation).
pub(crate) fn barred_from_hero(state: &GameState, unit: &CardInstance) -> bool {
    unit.memory.get(NO_HERO_ATTACK_TURN_KEY) == Some(&serde_json::Value::from(state.turn))
}

/// `face_threat_with`, `on_turn_swings` saying whether the player on turn still has this turn's attacks to
/// come (R3793000; `evaluate_priced` reads it off `NextSwing`). With `w.frozen_sick_before_swing` this turn's
/// refusals then apply (R4170000).
fn face_threat_from(auras: &AuraTable<'_>, attacker: PlayerId, w: &EvalWeights, on_turn_swings: bool) -> i32 {
    let state = auras.state();
    let mut attacks: Vec<(&CardInstance, i32, bool)> = Vec::new();
    // R1849005: while The Gauntlet acts, `attack_restriction` bars a Unit in its lanes from the hero;
    // asked of a unit only then (`active_units_of` and `can_swing` drop the rest).
    let gauntlet = w.gauntlet_bars_face_attacks && gauntlet_acts(state);
    let hero = StrikeAim::Hero(attacker.opponent());
    // R4064000: the attacks are this turn's only when the player on turn still has them to come.
    let swings_now = state.active == attacker && on_turn_swings;
    // R4170000: and then the engine's refusals of this turn apply to them.
    let refused_now = w.frozen_sick_before_swing && swings_now;
    let animating = animating_attackers(auras, attacker, w);
    for unit in acting_units_of(state, attacker).into_iter().chain(&animating) {
        let view = auras.read(unit);
        let ready = view.position == Position::Atk || (w.deft_defense_attacks && deft_in_defense(&view));
        // R5865500: a sure crit's double; a chance crit counts none.
        let swing = swing_attack(auras, unit, &view, swings_now, w);
        let attack = crit_strike_in(state, unit, &view.keywords, swing);
        if attack <= 0 || !ready {
            continue;
        }
        if !can_swing(state, unit, &view, w) {
            continue;
        }
        // R3793000: a unit its own Brittle tick destroys first deals nothing.
        if w.brittle_crumbles_before_swing && crumbles_before_swing(state, unit, &view, on_turn_swings) {
            continue;
        }
        // R4065000: nor does one the first tick of its own Burn and Toxic destroys first.
        if w.affliction_kills_before_swing
            && afflicted_before_swing(auras, unit, &view, on_turn_swings, true, w)
        {
            continue;
        }
        // R4170000: this turn a Frozen unit declares no attack, nor does one that entered this turn
        // without Rush or Charge (§4.2 step 1); with Rush and no Charge it may attack only Units (§6.1).
        if refused_now && (unit.frozen.is_some() || is_asleep(state, unit, &view.keywords)) {
            continue;
        }
        let sick_off_hero =
            refused_now && is_sick(state, unit) && !has_keyword(&view.keywords, KeywordKind::Charge);
        // R8389001: nor does one an Iron Mandate rotation barred this turn hit a hero.
        let barred_off_hero = refused_now && barred_from_hero(state, unit);
        let kept_sick_off_hero = kept_sick_bars(state, unit, &view, w, true);
        // R636: the next turn resets its exertion, so a Windfury unit swings twice; at the turn's end it is
        // sick only by its own text (R5745000), so only that and `may_hit_hero` keep a swing off the hero.
        // R3550001: an across-only unit never hits a hero; its flag is read first.
        let across_only =
            w.static_attack_flags_read && flags_of(state, unit).attacks_only_across == Some(true);
        let may_hit_hero = !sick_off_hero
            && !barred_off_hero
            && !kept_sick_off_hero
            && (!(gauntlet || across_only) || aim_restriction_in(auras, unit, hero).is_ok());
        // R8389002: a Flail unit's swings go at Units but for one.
        let swings = attacks_per_turn_in(auras, unit);
        let at_hero = hero_swings(unit, swings);
        attacks.extend((0..swings).map(|n| (unit, attack, may_hit_hero && n < at_hero)));
    }
    damage_past_taunts_from(auras, attacker.opponent(), &attacks, w, swings_now)
}

/// R1839001: whether a Dormant card is still asleep once its controller's next turn start counts it down.
fn sleeps_on(card: &CardInstance) -> bool {
    is_slumbering(card) && slumber_turns_of(card).is_none_or(|turns| turns > 1)
}

/// R9319000: the backrow cards `player`'s next turn start animates (R383), each a copy in Attack Position in
/// the unit zone it will enter, since the attack rules read a Unit's zone: its own lane's if open, else the
/// first free one, a Locked one last (R688). No aura reaches the copy. None while `player` is on turn.
pub(crate) fn animating_attackers(
    auras: &AuraTable<'_>,
    player: PlayerId,
    w: &EvalWeights,
) -> Vec<CardInstance> {
    let state = auras.state();
    let mut attackers: Vec<CardInstance> = Vec::new();
    if !w.animating_attackers_read || state.active == player {
        return attackers;
    }
    let mut taken: Vec<i32> = Vec::new();
    for slot in slots_of(player, Row::Backrow) {
        let Some(card) = card_at(state, slot) else {
            continue;
        };
        // `find_def` first: `redact`'s placeholder has none. `active_units_of` has a standing Unit already
        // (R1081000), and a GIGA never steps rows (R3546003).
        if find_def(Some(state), &card.def_id).is_none()
            || is_face_down(state, card)
            || is_standing_unit(state, card)
            || is_giga(card)
            || sleeps_on(card)
            || !has_stat_line(state, card)
            || !auras.unit_has(card, KeywordKind::AnimatedOnYourTurn)
        {
            continue;
        }
        let own = ZoneSlot {
            player,
            row: Row::Units,
            lane: slot.lane,
        };
        let to = if is_open(state, own) && !taken.contains(&own.lane) {
            Some(own)
        } else {
            first_entry_zone_where(state, player, Row::Units, |lane| !taken.contains(&lane))
        };
        let Some(to) = to else {
            continue;
        };
        taken.push(to.lane);
        // One that wakes as the turn starts takes its zone, summoning sick (R1839002).
        if is_slumbering(card) {
            continue;
        }
        let mut unit = card.clone();
        unit.zone = Zone::Field {
            player,
            row: Row::Units,
            lane: to.lane,
        };
        unit.position = Some(Position::Atk);
        attackers.push(unit);
    }
    attackers
}

/// R7203001, R7203005: the Attack `unit` swings with next, its Burn's given back if it ticks first.
fn swing_attack(
    auras: &AuraTable<'_>,
    unit: &CardInstance,
    view: &UnitView,
    swings_now: bool,
    w: &EvalWeights,
) -> i32 {
    let state = auras.state();
    if swings_now || !w.affliction_kills_before_swing || burn_on(unit) == 0 || !burns_this_turn(state, unit) {
        return view.attack;
    }
    let mut unburned = unit.clone();
    unburned.counters.burn = None;
    auras.read(&unburned).attack
}

/// §4.5 step 4: a Reborn unit comes back at 1 health.
const REBORN_HEALTH: i32 = 1;

/// One Taunt's standing in `damage_past_taunts`'s walk: the unit, its view, its shield and health left.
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

/// R4402000: one attacker's standing in `soak_past_taunts`'s walk: the Divine Shield and health the Taunts'
/// strikes back left it, and whether one destroyed it.
#[derive(Clone)]
struct AttackerStand {
    shield: bool,
    health: i32,
    destroyed: bool,
}

impl AttackerStand {
    fn of(view: &UnitView) -> Self {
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
/// `defender`'s hero once its Taunts soak the attackers they bind (those barred from the hero first, then the
/// smallest). §4.2 step 3: a Taunt binds only attackers `attack_restriction` lets attack it (R783002,
/// R783003). Each bound attacker is one §4.4 hit on it (R346, R63), capped after Armor by the Taunt's
/// guard (R2179005), a destroyed Reborn Taunt returning; lane strike (R94) and combat-only bonuses (R1120)
/// stay out. A hit barred from the hero (R1849005) lands nothing past the Taunts. The attacks are this
/// turn's: pools are read as they stand. Each read below needs its flag:
/// `w.static_attack_flags_read`: an attacker that Ignores Taunt, printed (R3560007) or given (R5865963), is
/// bound by none, and a carried Taunt binds none (R446).
/// `w.best_attack_order_past_taunts` (R3937000): the larger of the walk's two orders counts; with
/// `w.giga_cleave_read` (R4257000) the Cleave splash is the engine's and a third order counts when larger.
/// `w.pool_and_conversion_read`: a Burn or Toxic hit deals nothing (§4.4 step 3a, R4064001) and the
/// defender's pools soak once across the walk (step 3b, R4064000). `w.exile_on_damage_read` (R4065001): an
/// exiling hit or splash removes the Taunt with no Reborn body back. `w.strike_back_survival_read`
/// (R4402000): an attacker the Taunt's strike back destroys swings no more, and a Frenzy one that kills it
/// and survives swings again (R3543003). `w.splash_trample_read` (R4805000): a splash meets each unbinding
/// unit too, and a Trample excess goes to the hero (§4.4 step 9). `w.armor_wear_read` (R5228000): each hero
/// hit meets its Armor less earlier wear (R5183000). `w.lethal_guard_read` (R9318000): a hero hit lethal by
/// itself goes to a guard (`guards_lethal_hits`), and an Indestructible Taunt takes nothing. A hero hit's Burn
/// or Toxic rider adds none (R7203005).
pub fn damage_past_taunts_with(
    state: &GameState,
    defender: PlayerId,
    attacks: &[(&CardInstance, i32, bool)],
    w: &EvalWeights,
) -> i32 {
    damage_past_taunts_from(&AuraTable::with_units(state), defender, attacks, w, true)
}

/// `damage_past_taunts_with`, `swings_now` saying whether the attacks are this turn's: when not, each side
/// whose turn starts before they land meets them with its damage pools refilled (R4064000, `WalkPools`).
fn damage_past_taunts_from(
    auras: &AuraTable<'_>,
    defender: PlayerId,
    attacks: &[(&CardInstance, i32, bool)],
    w: &EvalWeights,
    swings_now: bool,
) -> i32 {
    let pools = WalkPools::of(auras.state(), defender, swings_now, w);
    let (mut best, breaker_behind, cleave_behind) =
        soak_past_taunts(auras, defender, attacks, w, WalkOrder::Ascending, pools);
    if breaker_behind {
        best = best.max(soak_past_taunts(auras, defender, attacks, w, WalkOrder::BreakerFirst, pools).0);
    }
    // R4257000: with `w.giga_cleave_read` only, so `cleave_behind` is false without it.
    if cleave_behind {
        best = best.max(soak_past_taunts(auras, defender, attacks, w, WalkOrder::CleaveFirst, pools).0);
    }
    best
}

/// R4064000: the damage pools (§4.4 step 3b) a walk of `defender`'s Taunts meets, and whether it reads them
/// and the conversions (step 3a, R4064001).
#[derive(Clone, Copy)]
struct WalkPools {
    read: bool,
    /// What the defender's pools soak between its Taunts and its hero.
    defender: i32,
    /// What the attacker's pools soak of one First Strike Taunt's strike back.
    attacker: i32,
}

impl WalkPools {
    /// `swings_now`: the attacks are this turn's. A side's pools refill first when its turn starts before the
    /// swings: the attacker's always, the defender's when the attacker is on turn with its attacks made.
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

/// The defender's Units as a walk leaves them.
#[derive(Clone)]
struct Bodies {
    stands: Vec<TauntStand>,
    /// The index in `stands` of the Taunt the walk is at; every later one still binds.
    at: usize,
    /// R4805000, R9318000: the hit units that bind nothing more, by id: `None` once destroyed with no body
    /// back.
    bystanders: IndexMap<String, Option<TauntStand>>,
}

impl Bodies {
    /// `unit` as the walk left it, `None` once gone.
    fn met(&mut self, auras: &AuraTable<'_>, unit: &CardInstance) -> Option<&mut TauntStand> {
        if !self.bystanders.contains_key(&unit.id) {
            let at = self.stands.iter().position(|stand| stand.unit.id == unit.id);
            if let Some(j) = at.filter(|&j| j >= self.at) {
                return self.stands.get_mut(j);
            }
            let stand = at.map_or_else(
                || TauntStand::of(unit.clone(), auras.unit_view(unit)),
                |j| self.stands[j].clone(),
            );
            self.bystanders.insert(unit.id.clone(), Some(stand));
        }
        self.bystanders.get_mut(&unit.id).and_then(Option::as_mut)
    }

    /// §4.5 step 4: Taunt `j`, still to be walked, is destroyed: a Reborn body with Taunt binds in its place,
    /// never if `exiled` (R1124).
    fn fell(&mut self, auras: &AuraTable<'_>, j: usize, exiled: bool, w: &EvalWeights) {
        if !exiled
            && has_keyword(&self.stands[j].view.keywords, KeywordKind::Reborn)
            && let Some((body, view)) = reborn_body(auras, &self.stands[j].unit, w)
        {
            self.stands[j] = TauntStand::of(body, view);
            return;
        }
        let gone = self.stands.remove(j);
        self.leave_behind(auras, &gone, exiled, w);
    }

    fn leave_behind(&mut self, auras: &AuraTable<'_>, gone: &TauntStand, exiled: bool, w: &EvalWeights) {
        if w.splash_trample_read || w.lethal_guard_read {
            self.bystanders
                .insert(gone.unit.id.clone(), left_behind(auras, gone, exiled, w));
        }
    }
}

/// R9318000: whether `unit`'s first `LethalHit` replacement, the one the engine asks, takes the hit to itself
/// (§4.4 step 4a, R1204). One with a `when` is left unread.
fn guards_lethal_hits(state: &GameState, unit: &CardInstance) -> bool {
    script_of(state, unit)
        .replacements
        .iter()
        .find(|def| def.on == ReplacementMoment::LethalHit)
        .is_some_and(|def| {
            matches!(def.where_, None | Some(ReplacementWhere::Field))
                && def.when.is_none()
                && def.instead.redirect == Some(InsteadRedirect::SelfCard)
        })
}

#[derive(Clone, Copy)]
struct Hit<'h> {
    attacker: &'h CardInstance,
    amount: i32,
    pierce: bool,
}

/// The hero a walk's hits land on, its Armor's wear (R5228000) and its guards (R9318000).
struct HeroHits<'a, 't> {
    auras: &'t AuraTable<'a>,
    hero: PlayerId,
    w: &'t EvalWeights,
    pools: WalkPools,
    /// The hero's §4.4 steps 2 and 3, read at the walk's first hit: a walk may land none (#8928).
    steps: Option<HeroHitSteps>,
    worn: i32,
    pool: i32,
    landed: i32,
    /// These two are read at the first hit that needs them.
    life: Option<i32>,
    guards: Option<Vec<&'a CardInstance>>,
    caught: usize,
    /// The guards the attack under way destroyed, and whether it exiled them (`settle`).
    felled: Vec<(String, bool)>,
}

impl<'a, 't> HeroHits<'a, 't> {
    fn new(auras: &'t AuraTable<'a>, hero: PlayerId, pools: WalkPools, w: &'t EvalWeights) -> Self {
        Self {
            auras,
            hero,
            w,
            pools,
            steps: None,
            worn: 0,
            pool: pools.defender,
            landed: 0,
            life: None,
            guards: None,
            caught: 0,
            felled: Vec::new(),
        }
    }

    fn again(&self) -> Self {
        Self {
            worn: self.worn,
            pool: self.pool,
            landed: self.landed,
            life: self.life,
            guards: self.guards.clone(),
            ..Self::new(self.auras, self.hero, self.pools, self.w)
        }
    }

    fn life_left(&mut self) -> i32 {
        let (state, hero) = (self.auras.state(), self.hero);
        *self.life.get_or_insert_with(|| effective_life(state, hero)) - self.landed
    }

    fn guards(&mut self) -> &[&'a CardInstance] {
        let (state, hero) = (self.auras.state(), self.hero);
        self.guards.get_or_insert_with(|| {
            active_units_of(state, hero)
                .into_iter()
                .filter(|unit| guards_lethal_hits(state, unit))
                .collect()
        })
    }

    /// The first guard still acting not in `asked`, in the engine's order.
    fn next_guard(&mut self, bodies: &mut Bodies, asked: &[&str]) -> Option<&'a CardInstance> {
        let auras = self.auras;
        self.guards().iter().copied().find(|guard| {
            !asked.contains(&guard.id.as_str())
                && bodies
                    .met(auras, guard)
                    .is_some_and(|stand| guards_lethal_hits(auras.state(), &stand.unit))
        })
    }

    /// A hit on the hero (§4.4 steps 2 to 4a): one lethal by itself goes to a guard, spending no Armor or pool
    /// here (R5183000, R4022000), a Trample excess past that guard coming back (R1204).
    fn land(&mut self, hit: Hit<'_>, bodies: &mut Bodies) {
        self.land_past(hit, bodies, Vec::new());
    }

    /// What `hit` deals the hero past its Armor and the pools, then the wear and the pool it leaves.
    fn past_armor(&mut self, hit: Hit<'_>) -> (i32, i32, i32) {
        let (state, hero) = (self.auras.state(), self.hero);
        let steps = self.steps.get_or_insert_with(|| HeroHitSteps::of(state, hero));
        let (mut worn, mut pool) = (self.worn, self.pool);
        let dealt = steps.wearing(hit.amount, hit.pierce, &mut worn);
        (soaked(&mut pool, dealt), worn, pool)
    }

    /// `asked`: the guards that caught this hit already.
    fn land_past(&mut self, mut hit: Hit<'_>, bodies: &mut Bodies, mut asked: Vec<&'a str>) {
        while hit.amount > 0 {
            let (dealt, worn, pool) = self.past_armor(hit);
            if self.w.lethal_guard_read && dealt > 0 {
                let left = self.life_left();
                if left > 0
                    && dealt >= left
                    && let Some(guard) = self.next_guard(bodies, &asked)
                {
                    self.caught += 1;
                    asked.push(guard.id.as_str());
                    hit.amount = self.strike(hit, guard, bodies, &mut asked);
                    continue;
                }
            }
            if self.w.armor_wear_read {
                self.worn = worn;
            }
            self.pool = pool;
            self.landed += dealt;
            return;
        }
    }

    /// `hit` on `struck`, or, while it would kill the Unit it is on, on the next guard not in `asked` (R1204).
    /// Returns the Trample excess past the Unit it lands on.
    fn strike(
        &mut self,
        hit: Hit<'_>,
        struck: &'a CardInstance,
        bodies: &mut Bodies,
        asked: &mut Vec<&'a str>,
    ) -> i32 {
        let (auras, state) = (self.auras, self.auras.state());
        let from = splash_side(auras, hit.attacker, &self.pools, self.w);
        let mut on = struck;
        loop {
            let Some(stand) = bodies.met(auras, on) else {
                return 0;
            };
            let blow = blow(
                &from,
                hit.amount,
                from.poisonous,
                &splashed(state, stand, self.pool),
            );
            let health = stand.health;
            if health > 0 && blow.dealt >= health {
                let mut passed = asked.clone();
                passed.push(on.id.as_str());
                if let Some(next) = self.next_guard(bodies, &passed) {
                    asked.push(next.id.as_str());
                    on = next;
                    continue;
                }
            }
            self.pool -= blow.soaked;
            let Some(stand) = bodies.met(auras, on) else {
                return 0;
            };
            if blow.pops_shield {
                stand.shield = false;
                return 0;
            }
            // One this same attack felled still stands: only its Armor counts.
            if health > 0 {
                stand.health -= blow.dealt;
                if blow.kills {
                    stand.health = stand.health.min(0);
                    self.felled.push((on.id.clone(), from.exiles));
                }
            }
            return if has_keyword(&from.view.keywords, KeywordKind::Trample) {
                (blow.dealt - health.max(0)).max(0)
            } else {
                0
            };
        }
    }

    fn attack_guard(&mut self, hit: Hit<'_>, id: &str, bodies: &mut Bodies) {
        let Some(guard) = self.guards().iter().copied().find(|guard| guard.id == id) else {
            return;
        };
        let mut asked = Vec::new();
        let excess = self.strike(hit, guard, bodies, &mut asked);
        self.land_past(
            Hit {
                amount: excess,
                ..hit
            },
            bodies,
            asked,
        );
    }

    /// The attack is over (§4.5 step 4). The Taunt the walk is at is left to it: returns whether it was exiled.
    fn settle(&mut self, bodies: &mut Bodies) -> bool {
        let (auras, w) = (self.auras, self.w);
        let mut current_exiled = false;
        for (id, exiled) in std::mem::take(&mut self.felled) {
            if let Some(met) = bodies.bystanders.get_mut(&id) {
                if let Some(stand) = met.as_ref().filter(|stand| stand.health <= 0) {
                    *met = left_behind(auras, stand, exiled, w);
                }
                continue;
            }
            match bodies.stands.iter().position(|stand| stand.unit.id == id) {
                Some(j) if j == bodies.at => current_exiled |= exiled,
                Some(j) if bodies.stands[j].health <= 0 => bodies.fell(auras, j, exiled, w),
                _ => {}
            }
        }
        current_exiled
    }
}

/// The order the attacks left past the Taunts go in (R9318000).
#[derive(Clone, Copy, PartialEq, Eq)]
enum FreeOrder {
    Smallest,
    Largest,
    /// At each guard until it falls, smallest first, the rest at the hero.
    GuardsFirst,
    /// At each guard the smallest that destroys it alone, the rest at the hero.
    BreakersFirst,
    /// `GuardsFirst`, the smallest that kills the hero by itself kept back for the hero.
    KillerLast,
}

struct PastTaunts<'a, 't, 's> {
    hero: HeroHits<'a, 't>,
    bodies: Bodies,
    standing: IndexMap<&'s str, AttackerStand>,
}

impl<'s> PastTaunts<'_, '_, 's> {
    /// What the walk deals the hero, `free` (ascending) being the attacks left: the largest of every order
    /// where a guard catches one of them.
    fn deal(mut self, free: &[(&'s CardInstance, i32, bool)]) -> i32 {
        let sum: i32 = free
            .iter()
            .filter(|(_, _, may_hit_hero)| *may_hit_hero)
            .map(|(_, attack, _)| *attack)
            .sum();
        let may_catch = self.hero.w.lethal_guard_read
            && (1..=sum).contains(&self.hero.life_left())
            && !self.hero.guards().is_empty();
        if !may_catch {
            return self.run(free, FreeOrder::Smallest).0;
        }
        let (mut best, caught) = self.again().run(free, FreeOrder::Smallest);
        if caught {
            for order in [
                FreeOrder::Largest,
                FreeOrder::GuardsFirst,
                FreeOrder::BreakersFirst,
                FreeOrder::KillerLast,
            ] {
                best = best.max(self.again().run(free, order).0);
            }
        }
        best
    }

    fn again(&self) -> Self {
        Self {
            hero: self.hero.again(),
            bodies: self.bodies.clone(),
            standing: self.standing.clone(),
        }
    }

    fn run(mut self, free: &[(&'s CardInstance, i32, bool)], order: FreeOrder) -> (i32, bool) {
        let mut left = free.to_vec();
        match order {
            FreeOrder::Smallest => {}
            FreeOrder::Largest => left.reverse(),
            FreeOrder::GuardsFirst | FreeOrder::BreakersFirst | FreeOrder::KillerLast => {
                let killer = (order == FreeOrder::KillerLast)
                    .then(|| self.killer(&left))
                    .flatten()
                    .map(|at| left.remove(at));
                for guard in self.hero.guards().to_vec() {
                    left = self.break_guard(guard, left, order == FreeOrder::BreakersFirst);
                }
                left.extend(killer);
            }
        }
        // R5229000, R7203005: no rider adds here.
        for (attacker, amount, may_hit_hero) in left {
            if let Some(hit) = self.at_hero(attacker, amount, may_hit_hero) {
                self.hero.land(hit, &mut self.bodies);
                self.hero.settle(&mut self.bodies);
            }
        }
        (self.hero.landed, self.hero.caught > 0)
    }

    /// R4064001: a converting hit deals the hero nothing; R4402000: a struck-down attacker has no swing.
    fn at_hero(&self, attacker: &'s CardInstance, amount: i32, may_hit_hero: bool) -> Option<Hit<'s>> {
        let (auras, state) = (self.hero.auras, self.hero.auras.state());
        if !may_hit_hero || struck_down(&self.standing, attacker) || self.hero.pools.converts(state, attacker)
        {
            return None;
        }
        Some(Hit {
            attacker,
            amount,
            pierce: strike_pierces_in(state, attacker, &auras.read(attacker).keywords),
        })
    }

    fn killer(&mut self, left: &[(&'s CardInstance, i32, bool)]) -> Option<usize> {
        let life = self.hero.life_left();
        left.iter().position(|&(attacker, amount, may_hit_hero)| {
            self.at_hero(attacker, amount, may_hit_hero)
                .is_some_and(|hit| self.hero.past_armor(hit).0 >= life)
        })
    }

    /// Sends those of `left` that may attack `guard` and hurt it at it until it falls (with `alone`, only the
    /// first that destroys it by itself); returns the rest.
    fn break_guard(
        &mut self,
        guard: &CardInstance,
        left: Vec<(&'s CardInstance, i32, bool)>,
        alone: bool,
    ) -> Vec<(&'s CardInstance, i32, bool)> {
        let (auras, w, pools) = (self.hero.auras, self.hero.w, self.hero.pools);
        let state = auras.state();
        let mut rest = Vec::new();
        let mut done = false;
        for (attacker, amount, may_hit_hero) in left {
            let stand = self.bodies.met(auras, guard).map(|stand| stand.clone());
            let Some(stand) = stand.filter(|_| !done) else {
                rest.push((attacker, amount, may_hit_hero));
                continue;
            };
            if struck_down(&self.standing, attacker) {
                continue;
            }
            let mine = auras.read(attacker);
            let pierce = strike_pierces_in(state, attacker, &mine.keywords);
            let met = self.standing.get(attacker.id.as_str());
            let hurts = if alone {
                breaks_alone(auras, attacker, amount, &stand, self.hero.pool, &pools, w)
            } else {
                stand.shield
                    || (!has_keyword(&stand.view.keywords, KeywordKind::Indestructible)
                        && !pools.converts(state, attacker)
                        && dealt_to(state, amount, &stand, pierce) > 0)
            };
            if !hurts
                || carried_out_of_combat(state, &stand.unit)
                || aim_restriction_in(auras, attacker, StrikeAim::Unit(&stand.unit)).is_err()
                || falls_to_first_strike(auras, attacker, &stand.unit, &stand.view, met, &pools, w)
            {
                rest.push((attacker, amount, may_hit_hero));
                continue;
            }
            done = alone;
            self.hero.attack_guard(
                Hit {
                    attacker,
                    amount,
                    pierce,
                },
                guard.id.as_str(),
                &mut self.bodies,
            );
            let fells = self
                .bodies
                .met(auras, guard)
                .is_none_or(|stand| stand.health <= 0);
            self.hero.settle(&mut self.bodies);
            // R4402000: the strike back.
            if w.strike_back_survival_read
                && takes_strike_back_in(&mine.keywords, &stand.view.keywords)
                && !(fells
                    && has_keyword(&mine.keywords, KeywordKind::FirstStrike)
                    && !has_keyword(&stand.view.keywords, KeywordKind::FirstStrike))
            {
                let me = self
                    .standing
                    .entry(attacker.id.as_str())
                    .or_insert_with(|| AttackerStand::of(&mine));
                strike_back_spares(auras, attacker, &stand, me, &pools, w);
            }
        }
        rest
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

/// `damage_past_taunts_with`'s walk in `order` (R3937000, R4257000), and whether a Taunt had a lone breaker
/// behind a smaller attacker, or a lone Cleave breaker splashing a later Taunt through a GIGA behind another
/// (`first_giga_splash_breaker`).
fn soak_past_taunts(
    auras: &AuraTable<'_>,
    defender: PlayerId,
    attacks: &[(&CardInstance, i32, bool)],
    w: &EvalWeights,
    order: WalkOrder,
    pools: WalkPools,
) -> (i32, bool, bool) {
    let state = auras.state();
    let mut breaker_behind = false;
    let mut cleave_behind = false;
    let mut free: Vec<(&CardInstance, i32, bool)> = attacks.to_vec();
    free.sort_by_key(|(_, attack, may_hit_hero)| (*may_hit_hero, *attack));
    // R446: a carried Taunt binds no attacker, and no attack may name it.
    let mut stands: Vec<TauntStand> = active_units_of(state, defender)
        .into_iter()
        .filter(|unit| !(w.static_attack_flags_read && carried_out_of_combat(state, unit)))
        .map(|unit| (unit, auras.read(unit)))
        .filter(|(_, view)| has_keyword(&view.keywords, KeywordKind::Taunt))
        .map(|(unit, view)| TauntStand::of(unit.clone(), view.into_owned()))
        .collect();
    // R9318000: an Indestructible Taunt never falls, so it is met last.
    let unbreakable = |stand: &TauntStand| {
        w.lethal_guard_read && has_keyword(&stand.view.keywords, KeywordKind::Indestructible)
    };
    stands.sort_by_key(|stand| (unbreakable(stand), stand.view.health + stand.view.armor));

    // R4064000, R5228000: what the defender's pools have left and the Armor worn off its hero, as the walk's
    // hits land in the order it counts them.
    let mut hero = HeroHits::new(auras, defender, pools, w);
    // R4402000: each attacker's standing after a Taunt's strike back (with `w`'s flag only).
    let mut standing: IndexMap<&str, AttackerStand> = IndexMap::new();
    let mut bodies = Bodies {
        stands,
        at: 0,
        bystanders: IndexMap::new(),
    };
    while bodies.at < bodies.stands.len() {
        let i = bodies.at;
        // R4402000, R636: an attacker a strike back destroyed makes none of its later swings.
        free.retain(|(attacker, _, _)| !struck_down(&standing, attacker));
        let target = StrikeAim::Unit(&bodies.stands[i].unit);
        // R3560007, R5865963: an attacker that Ignores Taunt, printed or given, is bound by no Taunt (§4.2
        // step 3 skips it).
        let (mut bound, mut unbound): (Vec<_>, Vec<_>) = free.into_iter().partition(|(attacker, _, _)| {
            !(w.static_attack_flags_read && ignores_taunt(state, attacker))
                && aim_restriction_in(auras, attacker, target).is_ok()
        });
        // R3937000: the smallest attacker that destroys this Taunt alone, when a smaller one comes first.
        if w.best_attack_order_past_taunts
            && let Some(at) = bound.iter().position(|(attacker, attack, _)| {
                breaks_alone(auras, attacker, *attack, &bodies.stands[i], hero.pool, &pools, w)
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
        // a GIGA; a wall with no GIGA left asks nothing more.
        if w.giga_cleave_read
            && bodies.stands[i..].iter().any(|stand| is_giga(&stand.unit))
            && let Some(at) = first_giga_splash_breaker(
                auras,
                &bound,
                &bodies.stands[i],
                &bodies.stands[i + 1..],
                hero.pool,
                &pools,
                w,
            )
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
        while bodies.stands[i].health > 0 && !poisoned && !exiled {
            let Some((attacker, attack, may_hit_hero)) = bound.next() else {
                break;
            };
            if struck_down(&standing, attacker) {
                continue;
            }
            let met = standing.get(attacker.id.as_str());
            if falls_to_first_strike(
                auras,
                attacker,
                &bodies.stands[i].unit,
                &bodies.stands[i].view,
                met,
                &pools,
                w,
            ) {
                if w.best_attack_order_past_taunts {
                    stopped.push((attacker, attack, may_hit_hero));
                }
                continue;
            }
            let mine = auras.read(attacker);
            let keywords = &mine.keywords;
            let exiling = exiles_what_it_damages(state, attacker, w);
            let pierce = strike_pierces_in(state, attacker, keywords);
            // R4064001: a hit that Burns or is Toxic instead deals the Taunt nothing.
            let converts = pools.converts(state, attacker);
            // R3937000: a hit the Taunt's Armor would take whole waits, with no hit or splash yet, unless a
            // Divine Shield would pop on it. R4064001: a converting one waits too.
            let walled = unbreakable(&bodies.stands[i]);
            if w.best_attack_order_past_taunts
                && !walled
                && !bodies.stands[i].shield
                && (converts || dealt_to(state, attack, &bodies.stands[i], pierce) <= 0)
            {
                stopped.push((attacker, attack, may_hit_hero));
                continue;
            }
            // The hit on the Taunt lands before its splash (§4.4 step 10), so it and its Trample excess meet
            // the pools first (R4064000). Step 1: a Divine Shield takes the whole hit, a converting one
            // included; step 3a (R4064001): a converting hit is the Taunt's counter, no damage. Step 2: Armor
            // comes off unless it pierces (R346); a hit it takes whole is no damage instance (R1361). Step
            // 3b: pools soak what they can unless the Taunt is Indestructible (R9318000).
            let dealt = if bodies.stands[i].shield || converts || walled {
                0
            } else if has_keyword(&bodies.stands[i].view.keywords, KeywordKind::Indestructible) {
                dealt_to(state, attack, &bodies.stands[i], pierce)
            } else {
                soaked(&mut hero.pool, dealt_to(state, attack, &bodies.stands[i], pierce))
            };
            // R4402000: the Taunt's strike back, on the stand as the hit finds it. The hit destroys the Taunt
            // as the walk below reads it: no shield, some damage, no Indestructible, and its health or more,
            // Poisonous or exiling (R1124), or any on a Fragile Taunt (R5236010, R347). §4.3: none for a
            // Ranged attacker from a non-Ranged Taunt (R783000), or a First Strike one from a Taunt without
            // it that its hit destroys (step 1); any other lands even then (step 2, R59).
            let fragile = has_keyword(&bodies.stands[i].view.keywords, KeywordKind::Fragile);
            let fells = dealt > 0
                && !has_keyword(&bodies.stands[i].view.keywords, KeywordKind::Indestructible)
                && (dealt >= bodies.stands[i].health
                    || has_keyword(keywords, KeywordKind::Poisonous)
                    || exiling
                    || fragile);
            let survives = !w.strike_back_survival_read
                || !takes_strike_back_in(keywords, &bodies.stands[i].view.keywords)
                || (fells
                    && has_keyword(keywords, KeywordKind::FirstStrike)
                    && !has_keyword(&bodies.stands[i].view.keywords, KeywordKind::FirstStrike))
                || strike_back_spares(
                    auras,
                    attacker,
                    &bodies.stands[i],
                    standing
                        .entry(attacker.id.as_str())
                        .or_insert_with(|| AttackerStand::of(&mine)),
                    &pools,
                    w,
                );
            // R3543003: a Frenzy attacker that destroys the Unit it attacked and survives attacks again; an
            // exiled Taunt is not destroyed (R1124), so it frees none.
            if w.strike_back_survival_read
                && fells
                && survives
                && !exiling
                && has_keyword(keywords, KeywordKind::Frenzy)
            {
                frenzied = Some((attacker, attack, may_hit_hero));
            }
            let shielded = std::mem::take(&mut bodies.stands[i].shield);
            let excess = dealt - bodies.stands[i].health;
            bodies.stands[i].health -= dealt;
            // Step 9: what Trample lands beyond the Taunt's health is a hit on the hero (R63).
            if has_keyword(keywords, KeywordKind::Trample) && excess > 0 {
                let hit = Hit {
                    attacker,
                    amount: excess,
                    pierce,
                };
                hero.land(hit, &mut bodies);
            }
            // The splash is the attack's (R63), so it lands even when the hit is stopped. Only a later Taunt
            // binds; with `w.splash_trample_read` a unit binding nothing more takes it as the walk left it
            // (R4805000).
            if has_keyword(keywords, KeywordKind::Cleave) {
                let from = splash_side(auras, attacker, &pools, w);
                let tramples = has_keyword(keywords, KeywordKind::Trample);
                let struck =
                    cleaved_neighbours_in(state, keywords, &bodies.stands[i].unit, w.giga_cleave_read);
                for neighbour in struck {
                    let at = bodies
                        .stands
                        .iter()
                        .position(|stand| stand.unit.id == neighbour.id);
                    let binds = at.is_some_and(|j| j > i);
                    if !binds && (!w.splash_trample_read || at == Some(i)) {
                        continue;
                    }
                    let Some(stand) = bodies.met(auras, &neighbour) else {
                        continue;
                    };
                    let (excess, kills) = splash_onto(state, &from, attack, tramples, stand, &mut hero.pool);
                    let hit = Hit {
                        attacker,
                        amount: excess,
                        pierce,
                    };
                    hero.land(hit, &mut bodies);
                    if !kills {
                        continue;
                    }
                    if binds {
                        // Only later stands go, so `i` holds.
                        if let Some(j) = bodies
                            .stands
                            .iter()
                            .position(|stand| stand.unit.id == neighbour.id)
                        {
                            bodies.fell(auras, j, exiling, w);
                        }
                    } else if let Some(met) = bodies.bystanders.get_mut(&neighbour.id)
                        && let Some(stand) = met
                    {
                        *met = left_behind(auras, stand, exiling, w);
                    }
                }
            }
            exiled = hero.settle(&mut bodies);
            if shielded || dealt <= 0 {
                continue;
            }
            // Step 7: Poisonous destroys with any damage, as any hit does a Fragile Taunt (R5236010).
            poisoned = has_keyword(keywords, KeywordKind::Poisonous) || fragile;
            // R1124, R4065001: an exiling hit removes it with any damage dealt.
            exiled |= exiling;
        }
        unbound.extend(bound);
        // R3937000: a destroyed Taunt frees the attackers that waited on it (a Reborn body binds them again).
        if bodies.stands[i].health <= 0 || poisoned || exiled {
            unbound.extend(stopped);
        }
        // R4402000, R3543003: Frenzy gives its attacker one swing back (R9659000), never past
        // `attacks_per_turn`, with the hit's own hero permission, before any Reborn body returns.
        // R8389002: a Flail unit whose hero swing made the kill gets one back, the rest for Units.
        if let Some((attacker, attack, may_hit_hero)) = frenzied {
            let left = unbound
                .iter()
                .filter(|(waiting, _, _)| waiting.id == attacker.id)
                .count();
            let left = i32::try_from(left).unwrap_or(i32::MAX);
            let fresh = (attacks_per_turn_in(auras, attacker) - left).clamp(0, 1);
            let at_hero = hero_swings(attacker, fresh);
            unbound.extend((0..fresh).map(|n| (attacker, attack, may_hit_hero && n < at_hero)));
        }
        unbound.sort_by_key(|(_, attack, may_hit_hero)| (*may_hit_hero, *attack));
        free = unbound;
        // §4.5 step 4: a destroyed Reborn Taunt comes back and binds what is left.
        if (bodies.stands[i].health <= 0 || poisoned)
            && !exiled
            && has_keyword(&bodies.stands[i].view.keywords, KeywordKind::Reborn)
            && let Some((body, view)) = reborn_body(auras, &bodies.stands[i].unit, w)
        {
            bodies.stands[i] = TauntStand::of(body, view);
            continue;
        }
        // R4805000: a later splash meets its body without Taunt, or nothing.
        if bodies.stands[i].health <= 0 || poisoned || exiled {
            let gone = bodies.stands[i].clone();
            bodies.leave_behind(auras, &gone, exiled, w);
        }
        bodies.at += 1;
    }

    let walk = PastTaunts {
        hero,
        bodies,
        standing,
    };
    (walk.deal(&free), breaker_behind, cleave_behind)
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
/// (R4064000): with `tramples` the excess past the stand's health, a hit on its hero (step 9, R63), and
/// whether it destroys the stand.
fn splash_onto(
    state: &GameState,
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
    let excess = if tramples {
        (splash.dealt - stand.health.max(0)).max(0)
    } else {
        0
    };
    stand.health -= splash.dealt;
    (excess, splash.kills)
}

/// The side a Cleave splash of `attacker`, or its hit on a guard, comes from. Combat-only bonuses stay out:
/// it is Poisonous by its own keyword (`side_of`).
fn splash_side(auras: &AuraTable<'_>, attacker: &CardInstance, pools: &WalkPools, w: &EvalWeights) -> Side {
    let state = auras.state();
    let mut from = side_of_view(state, attacker, auras.unit_view(attacker));
    from.converts = if pools.read {
        converts_to(state, attacker)
    } else {
        None
    };
    // R4065001: exiling by these weights' flag, not `side_of`'s `AI_EVAL`.
    from.exiles = exiles_what_it_damages(state, attacker, w);
    from
}

/// The side a Cleave splash, or a hit on a guard, meets on `stand`, as earlier hits and the pools left it.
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
        covered: friendly_damage_taker(state, &stand.unit).is_some(),
        riders: Riders::default(),
    }
}

/// R4805000: what a later Cleave splash meets of a unit the walk destroyed: its Reborn body (`reborn_return`,
/// §4.5 step 4) unless it was exiled (R1124), else nothing.
fn left_behind(
    auras: &AuraTable<'_>,
    stand: &TauntStand,
    exiled: bool,
    w: &EvalWeights,
) -> Option<TauntStand> {
    (!exiled && has_keyword(&stand.view.keywords, KeywordKind::Reborn)).then(|| {
        let (body, view) = reborn_return_in(auras, &stand.unit, w);
        TauntStand::of(body, view)
    })
}

/// R3937000: whether `attacker`'s one hit of `attack` destroys `stand` as the walk left it: no Divine Shield
/// takes it, no First Strike kills the attacker first, and past the Armor it deals at least the stand's
/// health, or any damage if Poisonous, on a Fragile stand (R5236010) or exiling by `w`'s flag (R4065001).
/// Nothing breaks an Indestructible one (R5865966, R9318000). With `pools.read`, a converting hit destroys
/// nothing (R4064001); `pool` soaks first (R4064000).
fn breaks_alone(
    auras: &AuraTable<'_>,
    attacker: &CardInstance,
    attack: i32,
    stand: &TauntStand,
    mut pool: i32,
    pools: &WalkPools,
    w: &EvalWeights,
) -> bool {
    let state = auras.state();
    let indestructible = has_keyword(&stand.view.keywords, KeywordKind::Indestructible);
    if stand.shield
        || (w.lethal_guard_read && indestructible)
        || pools.converts(state, attacker)
        || falls_to_first_strike(auras, attacker, &stand.unit, &stand.view, None, pools, w)
    {
        return false;
    }
    let mine = auras.read(attacker);
    let pierce = strike_pierces_in(state, attacker, &mine.keywords);
    let dealt = dealt_to(state, attack, stand, pierce);
    let dealt = if indestructible {
        dealt
    } else {
        soaked(&mut pool, dealt)
    };
    dealt > 0
        && (dealt >= stand.health
            || has_keyword(&mine.keywords, KeywordKind::Poisonous)
            || exiles_what_it_damages(state, attacker, w)
            || has_keyword(&stand.view.keywords, KeywordKind::Fragile))
}

/// R4257000: the index in `bound` of the first Cleave attacker that `breaks_alone` `stand` and whose splash
/// (`cleaved_neighbours_in`, R3546001) meets a Taunt still to walk in `later`, `stand` or that Taunt GIGA.
fn first_giga_splash_breaker(
    auras: &AuraTable<'_>,
    bound: &[(&CardInstance, i32, bool)],
    stand: &TauntStand,
    later: &[TauntStand],
    pool: i32,
    pools: &WalkPools,
    w: &EvalWeights,
) -> Option<usize> {
    bound.iter().position(|(attacker, attack, _)| {
        cleaved_neighbours_in(auras.state(), &auras.read(attacker).keywords, &stand.unit, true)
            .iter()
            .any(|neighbour| {
                later
                    .iter()
                    .any(|next| next.unit.id == neighbour.id && (is_giga(&stand.unit) || is_giga(&next.unit)))
            })
            && breaks_alone(auras, attacker, *attack, stand, pool, pools, w)
    })
}

/// §4.3 step 1 and R93, as `subsystems::lethal`'s private `falls_to_first_strike` reads it: a First Strike
/// Taunt strikes an attacker without it first, and one that falls never lands its hit. The strike back runs
/// the §4.4 steps that can stop it (Divine Shield, Armor, which a Pierce Taunt skips, R346, the attacker's
/// own cap, R2179005, Indestructible, the zero rule); a Poisonous Taunt destroys with any damage, as any
/// damage does a Fragile attacker (R5236010) and, by `w`'s flag, an exiling Taunt's (R4065001; `lethal`'s
/// copy ignores exile). A Ranged attacker takes none from a non-Ranged Taunt (R783000). With `pools.read`, a
/// converting Taunt destroys nothing (R4064001) and the attacker's whole pool meets the strike (R4064000).
/// With a `standing` (R4402000) the attacker meets what earlier strikes back left.
fn falls_to_first_strike(
    auras: &AuraTable<'_>,
    attacker: &CardInstance,
    taunt: &CardInstance,
    view: &UnitView,
    standing: Option<&AttackerStand>,
    pools: &WalkPools,
    w: &EvalWeights,
) -> bool {
    let state = auras.state();
    if pools.converts(state, taunt) {
        return false;
    }
    if view.attack <= 0 || !has_keyword(&view.keywords, KeywordKind::FirstStrike) {
        return false;
    }
    let mine = auras.read(attacker);
    if !takes_strike_back_in(&mine.keywords, &view.keywords) {
        return false;
    }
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
    let strike = crit_strike_in(state, taunt, &view.keywords, view.attack);
    let dealt = struck(
        state,
        attacker,
        mine.armor,
        taunt,
        &view.keywords,
        strike,
        pools.attacker,
    );
    dealt > 0
        && (has_keyword(&view.keywords, KeywordKind::Poisonous)
            || exiles_what_it_damages(state, taunt, w)
            || has_keyword(&mine.keywords, KeywordKind::Fragile)
            || dealt >= health)
}

/// R4402000: whether `attacker` survives `stand`'s strike back (§4.3: step 1's when only the Taunt has First
/// Strike, else step 2's), updating its standing `me` by the steps and pools `falls_to_first_strike` reads
/// (R346, R2179005, R5236010, R4065001, R4064001, R4064000). The caller asks only when one comes (R783000).
fn strike_back_spares(
    auras: &AuraTable<'_>,
    attacker: &CardInstance,
    stand: &TauntStand,
    me: &mut AttackerStand,
    pools: &WalkPools,
    w: &EvalWeights,
) -> bool {
    let state = auras.state();
    let strike = crit_strike_in(state, &stand.unit, &stand.view.keywords, stand.view.attack);
    if strike <= 0 {
        return true;
    }
    if me.shield {
        me.shield = false;
        return true;
    }
    let mine = auras.read(attacker);
    if has_keyword(&mine.keywords, KeywordKind::Indestructible) || pools.converts(state, &stand.unit) {
        return true;
    }
    let dealt = struck(
        state,
        attacker,
        mine.armor,
        &stand.unit,
        &stand.view.keywords,
        strike,
        pools.attacker,
    );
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

/// §4.5 step 4: the body a destroyed Reborn unit comes back as, a reset instance (R78) without Reborn at
/// `REBORN_HEALTH`, and its view: a printed Divine Shield returns, a granted keyword, a buff or Defense
/// Position's Taunt does not. With `w.reborn_body_read` (R4798000) it is the engine's (`reborn_body_of`,
/// R2618000, R175), else the unit reset to its owner.
pub(crate) fn reborn_return(
    state: &GameState,
    unit: &CardInstance,
    w: &EvalWeights,
) -> (CardInstance, UnitView) {
    reborn_return_in(&AuraTable::lazy(state), unit, w)
}

/// `reborn_return` through one evaluation's `AuraTable`: the body is an altered copy, read afresh.
fn reborn_return_in(auras: &AuraTable<'_>, unit: &CardInstance, w: &EvalWeights) -> (CardInstance, UnitView) {
    let state = auras.state();
    let mut body = if w.reborn_body_read {
        reborn_body_of(state, unit)
    } else {
        let mut body = unit.clone();
        reset_instance(&mut body);
        body
    };
    body.reborn_spent = Some(true);
    body.damage = (auras.read(&body).max_health - REBORN_HEALTH).max(0);
    let view = auras.unit_view(&body);
    (body, view)
}

/// §4.5 step 4: a destroyed Reborn Taunt's body (`reborn_return`), or nothing when the body has no Taunt.
fn reborn_body(
    auras: &AuraTable<'_>,
    taunt: &CardInstance,
    w: &EvalWeights,
) -> Option<(CardInstance, UnitView)> {
    let (body, view) = reborn_return_in(auras, taunt, w);
    has_keyword(&view.keywords, KeywordKind::Taunt).then_some((body, view))
}

/// What destroying `unit` takes off the board: its `unit_worth` less, while Reborn is unspent (§4.5
/// step 4), its body's worth, and less its whole `death_price`, as the body's (R2424000). A spent Reborn is
/// gone from its keywords (§10.4).
pub fn kill_worth(state: &GameState, unit: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    let worth = unit_worth(state, unit, w, prices) - death_price(state, unit, w, prices);
    if !unit_has(state, unit, KeywordKind::Reborn) {
        return worth;
    }
    let (body, _) = reborn_return(state, unit, w);
    worth - unit_worth(state, &body, w, prices)
}

/// R923003: `seat` uses the sandbox's tool `op` on probe world `state`, one node (`simulate`): `None` when
/// the counter refuses; `Some(None)` when the tool is refused (checked first), the step fails, prompts or
/// ends the game.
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

/// R2424000, R2687000: what `unit`'s Death (a unit's or backrow card's) leaves its controller on sandbox
/// `before` (R923000): its evaluation after the destroy, which runs the Death, less after a remove, which
/// does not (R923003), less any Reborn body; R5678001: plus `launch_text_price`'s share for a piece that
/// answers its launch. `since` prices what the Death shuffles in (R9090000). `None`: counter spent;
/// `Some(None)`: the destroy spared it, or a step prompts or ends the game.
fn death_probe(
    before: &GameState,
    seat: PlayerId,
    unit: &CardInstance,
    since: &Prices,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let destroy = SandboxOp::Destroy {
        instance_id: unit.id.clone(),
    };
    let mark = exit_mark(before);
    let Some(destroyed) = sandbox_step(before, seat, destroy, counter)? else {
        return Some(None);
    };
    // R174, R2687000: a card that never left the field is one the destroy spared (Indestructible); one back
    // under the same id left all the same: a Reborn body, or a card its own Death returns (Stinkyscape #112
    // Job Application).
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
        evaluate_priced(&destroyed, owner, NextSwing::Enemy, &AI_EVAL, since)
            - evaluate_priced(&removed, owner, NextSwing::Enemy, &AI_EVAL, since)
            - reborn
            + launch,
    ))
}

/// R5678001: whether `card` is a `launch_death_def_ids` piece with a "When launched" (R1852003).
fn answers_launch(state: &GameState, card: &CardInstance) -> bool {
    AI_SEARCH
        .launch_death_def_ids
        .contains(&identity_of(&card.def_id))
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

/// `card` of `seat`'s hand as played: a Unit on its field, a Field Spell in its backrow; else `Some(None)`.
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

/// R923001: hand Unit `card` of `seat`'s, a fresh copy of its definition and face, spawned where a summon
/// would go (`first_entry_zone`; on a full row the first single-card pile is removed first); R5309000, R9762001: a
/// GIGA or a wide one at a summon's anchor (`spawn_hand_sized`). `None`: counter refused; `Some(None)`: no zone can be made,
/// or a tool is refused.
fn spawn_hand_unit(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    counter: &dyn NodeCounter,
) -> Option<Option<(GameState, CardInstance)>> {
    let size = giga::entry_size(world, card, Row::Units);
    if size != giga::Size::One {
        return spawn_hand_sized(world, seat, card, size, Row::Units, counter);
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

/// `card` spawned on `slot` of sandbox `room` (one node, `sandbox_step`), and the card there; `None`: counter
/// spent; `Some(None)`: refused.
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

/// R923001, R2565000, R2687000: hand Field Spell `card` of `seat`'s, fresh, set where a play would go
/// (`first_entry_zone`), with the state after and the card; R5309000: a GIGA one at a play's anchor. `None`
/// and `Some(None)` as `spawn_hand_unit`: a full backrow or a refused tool.
fn spawn_hand_field_spell(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    counter: &dyn NodeCounter,
) -> Option<Option<(GameState, CardInstance)>> {
    let size = giga::entry_size(world, card, Row::Backrow);
    if size != giga::Size::One {
        return spawn_hand_sized(world, seat, card, size, Row::Backrow, counter);
    }
    let Some(slot) = first_entry_zone(world, seat, Row::Backrow) else {
        return Some(None);
    };
    spawn_at(world, seat, card, slot, counter)
}

/// R391, R5309000: the leftmost anchor in `row` of `seat`'s side whose zones at `size` (`Size::slots`) are
/// each open or freed by tributing at most `tribute` of the seat's own Units (`freed_by_tribute`), with those
/// Units' ids; `None` when none is in reach.
fn tribute_anchor(
    world: &GameState,
    seat: PlayerId,
    size: giga::Size,
    row: Row,
    tribute: usize,
) -> Option<(jackioh_engine::ZoneSlot, Vec<String>)> {
    let own: Vec<String> = units_on_field_of(world, seat)
        .into_iter()
        .map(|unit| unit.id.clone())
        .collect();
    slots_of(seat, row).into_iter().find_map(|anchor| {
        let mut paid: Vec<String> = Vec::new();
        for slot in size.slots(anchor)? {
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

/// R5309000: hand card `card` of `seat`'s that enters at `size` (R3546002), spawned into `row` at a play's anchor
/// (R3546000): the leftmost fit (`giga::entry_anchor`), else the leftmost its Tribute can clear
/// (`tribute_anchor`, R391), those Units removed first. `None`: counter refused; `Some(None)`: no anchor can
/// be made, or a tool is refused.
fn spawn_hand_sized(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    size: giga::Size,
    row: Row,
    counter: &dyn NodeCounter,
) -> Option<Option<(GameState, CardInstance)>> {
    let (anchor, paid) = match giga::entry_anchor(world, seat, size, row) {
        Some(anchor) => (anchor, Vec::new()),
        None => {
            let tribute = usize::try_from(tribute_cost_of(world, card)).unwrap_or(0);
            let Some(found) = tribute_anchor(world, seat, size, row, tribute) else {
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

/// R2424000, R2687000: `death_probe` for a hand Unit or Field Spell of `seat`'s, placed or set first.
fn spawned_death_probe(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    since: &Prices,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let Some((placed, spawned)) = spawn_hand_card(world, seat, card, counter)? else {
        return Some(None);
    };
    death_probe(&placed, seat, &spawned, since, counter)
}

/// R5460000: sandbox `before` (R923000) after `seat`'s `play` (one node plus its step's cost, R4595003).
/// `None` when the counter is spent; `Some(None)` when the play is refused, prompts or ends the game.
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

/// R5460000: `death_probe` for hand Unit or Field Spell `card` of `seat`'s, spawned first and `play` made
/// after (a fresh spawn holds no keyword); `Some(None)` when either fails or leaves the card no piece.
fn spawned_piece_probe(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    play: &ActionBody,
    since: &Prices,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let Some((placed, spawned)) = spawn_hand_card(world, seat, card, counter)? else {
        return Some(None);
    };
    let Some(cast) = play_probe(&placed, seat, play, counter)? else {
        return Some(None);
    };
    match find_instance(&cast, &spawned.id) {
        Some(now) if is_starship_piece(&cast, now) => death_probe(&cast, seat, now, since, counter),
        _ => Some(None),
    }
}

/// R5460000, R2566000: the Starship Piece prices a castable hand Spell of `seat`'s would add, on probe world
/// `world` (R185) after `death_prices`'s `known`, within `AI_PIECE_GRANT_PROBE_NODES`. Each Spell (one per
/// definition and face) is played once on a sandbox copy (R923000) by its first `legal_actions` play (a
/// Cloaked face-down set is none). An own unpriced non-piece (a unit, a readable backrow card, a hand Unit or
/// Field Spell) that is a piece after is priced as `death_prices` prices one: in place, or spawned from hand
/// with the Spell played again. `DeathPrice::key` omits granted keywords, so a line granting the keyword
/// reads the price, and `death_price` none before (`leaves_behind`). No such Spell or card spends no node.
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
    let since = Prices::created_only(world, seat);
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
                spawned_piece_probe(&sandbox, seat, card, play, &since, &probes)
            } else {
                death_probe(&cast, seat, now, &since, &probes)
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

/// R2424000, R4024000: the Death prices a decision of `seat`'s passes (`Prices`), on probe world `world`
/// (R185), each card once per controller (`DeathPrice::is_for`), the seat's first in each group: every unit
/// with a live Death on either field; (R2687000) every readable backrow card with one (never a face-down
/// enemy card); each hand Unit and Field Spell with one (R923001), sharing the price of the seat's board
/// copy; R2566000: last, each Starship Piece without one. On a sandbox copy (R923000), automatic turn end off
/// (R345, R82), only the root passed (R923003, R9090000), within `AI_DEATH_PROBE_NODES`; R5460000: then
/// `piece_grant_prices`.
pub fn death_prices(world: &GameState, seat: PlayerId, counter: &dyn NodeCounter) -> Vec<DeathPrice> {
    if AI_EVAL.death == 0.0 || world.pending.is_some() || world.result.is_some() {
        return Vec::new();
    }
    let field = active_units_of(world, seat)
        .into_iter()
        .chain(active_units_of(world, seat.opponent()))
        .map(|unit| (unit, false));
    // R2687000: then the readable backrow cards, the seat's first, never a standing Unit (above, R1081000)
    // nor a face-down enemy card (R185).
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
        let since = Prices::created_only(world, seat);
        let probes = create_sub_counter(counter, AI_DEATH_PROBE_NODES);
        for (key, card, in_hand) in candidates {
            let probed = if in_hand {
                spawned_death_probe(&sandbox, seat, card, &since, &probes)
            } else {
                death_probe(&sandbox, seat, card, &since, &probes)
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

/// R2477000, R2689000: the hooks a turn fires for a card's controller (§6.2, R62): its own turn's start and
/// end, then the opponent's start, queued after that player's own hooks (R68).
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

/// R2477000, R3064000: `before` after `step` and the `settle` loop draining it, as `reduce` steps a game:
/// under its pool hold (R2201001), on the state's own random stream with the cursor written back (CLAUDE.md
/// rule 4); and the nodes the events the two emitted cost past its one (`events_surcharge`, R4595003,
/// R8038000).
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
        (next, events_surcharge(&events))
    })
}

/// `settled_after` for one node: `None`: counter refused; `Some(None)`: the step panics (`note_sim_panic`),
/// prompts or ends the game, which its callers neither answer nor price (R9457000: `hook_firing_price` does).
fn settled_once(
    before: &GameState,
    counter: &dyn NodeCounter,
    step: impl FnOnce(&mut EngineSink<'_>),
) -> Option<Option<GameState>> {
    settled_charging(before, counter, false, step)
}

/// R5247000, R4595003: `settled_once`, then what the step's events cost past its one node
/// (`events_surcharge`), as far as `counter` gives: a staged event is a real engine step, its trigger chain
/// cut by the engine's cap.
fn settled_charged(
    before: &GameState,
    counter: &dyn NodeCounter,
    step: impl FnOnce(&mut EngineSink<'_>),
) -> Option<Option<GameState>> {
    settled_charging(before, counter, true, step)
}

fn settled_charging(
    before: &GameState,
    counter: &dyn NodeCounter,
    charged: bool,
    step: impl FnOnce(&mut EngineSink<'_>),
) -> Option<Option<GameState>> {
    Some(
        settled_raw(before, counter, charged, step)?
            .filter(|after| after.pending.is_none() && after.result.is_none()),
    )
}

/// `settled_charging`'s step, the state as it left it, an open prompt or an ended game included; `Some(None)`
/// for a panic (`note_sim_panic`).
fn settled_raw(
    before: &GameState,
    counter: &dyn NodeCounter,
    charged: bool,
    step: impl FnOnce(&mut EngineSink<'_>),
) -> Option<Option<GameState>> {
    if !counter.take() {
        return None;
    }
    match catch_unwind(AssertUnwindSafe(|| settled_after(before, step))) {
        Ok((after, surcharge)) => {
            if charged {
                for _ in 0..surcharge {
                    if !counter.take() {
                        break;
                    }
                }
            }
            Some(Some(after))
        }
        Err(payload) => {
            note_sim_panic(counter, payload.as_ref());
            Some(None)
        }
    }
}

/// `after`'s gain for `owner` over `before`: its evaluation's rise plus `AI_EVAL.next_turn_mana` per crystal
/// gained, which the evaluation does not count.
fn gain_over(after: &GameState, before: &GameState, owner: PlayerId) -> f64 {
    gain_since(after, before, owner, Prices::NONE)
}

/// `gain_over`, with what a turn hook shuffled in since the decision's root (`Prices::created_only`, R9090000).
fn gain_since(after: &GameState, before: &GameState, owner: PlayerId, since: &Prices) -> f64 {
    let gained = after.players[owner].mana.current - before.players[owner].mana.current;
    evaluate_priced(after, owner, NextSwing::Enemy, &AI_EVAL, since)
        - evaluate_priced(before, owner, NextSwing::Enemy, &AI_EVAL, since)
        + AI_EVAL.next_turn_mana * f64::from(gained)
}

/// R2477000: one firing of `holder`'s `hook` on `before` (`gain_since`), queued as its controller's turn
/// queues it (`queue_hook`, R68); one node, as in `settled_once`. R7388000: a chance card's at its odds.
/// R9457000: a prompt it opens is answered at its best, a node an answer tried, and a staying card's answered
/// firing never prices above 0: its answer is not a gain each turn repeats.
fn hook_firing_price(
    before: &GameState,
    holder: &TriggerHolder,
    hook: HookName,
    since: &Prices,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    // R8417002: a turn-scorer's Start of turn is fired once a decision.
    if hook == HookName::StartOfTurn && !probe_fires_start(counter, before, holder) {
        return Some(None);
    }
    if let Some(odds) = rolled_odds(before, &holder.card) {
        let Some(miss) = odds_firing_price(before, holder, hook, since, counter, 0)? else {
            return Some(None);
        };
        let Some(hit) = odds_firing_price(before, holder, hook, since, counter, PERCENT)? else {
            return Some(None);
        };
        return Some(Some((1.0 - odds) * miss + odds * hit));
    }
    let Some(fired) = settled_raw(before, counter, false, |sink| {
        queue_hook(sink, holder, hook);
    })?
    else {
        return Some(None);
    };
    let asked = fired.pending.is_some();
    let Some(after) = answered_out(fired, AnswersTried::Drawn, AI_TURN_HOOK_PROBE_ANSWERS, counter)? else {
        return Some(None);
    };
    let gain = gain_since(&after, before, holder.controller, since);
    Some(Some(if asked && stays_on_field(before, &holder.card) {
        gain.min(0.0)
    } else {
        gain
    }))
}

/// R7388000: `card`'s `chance` as it reads now, in [0, 1]; `None` when it prints none.
fn rolled_odds(state: &GameState, card: &CardInstance) -> Option<f64> {
    if !params_of(state, &card.def_id)
        .iter()
        .any(|param| param.key == CHANCE_KEY)
    {
        return None;
    }
    let percent = param_value(state, Some(card), CHANCE_KEY, ParamValueOptions::default()).clamp(0, PERCENT);
    Some(f64::from(percent) / f64::from(PERCENT))
}

/// R7388000: one firing with the card's `chance` set to `percent`; a loss costs `lethal_threat`.
fn odds_firing_price(
    before: &GameState,
    holder: &TriggerHolder,
    hook: HookName,
    since: &Prices,
    counter: &dyn NodeCounter,
    percent: i32,
) -> Option<Option<f64>> {
    let mut tuned = before.clone();
    if let Some(card) = find_instance_mut(&mut tuned, &holder.card.id) {
        card.tuning
            .get_or_insert_with(Tuning::default)
            .set
            .get_or_insert_with(IndexMap::new)
            .insert(CHANCE_KEY.to_string(), percent);
    }
    let Some(after) = settled_raw(&tuned, counter, false, |sink| {
        queue_hook(sink, holder, hook);
    })?
    else {
        return Some(None);
    };
    if after.pending.is_some() {
        return Some(None);
    }
    if let Some(result) = &after.result {
        return Some(
            (outcome_for(result, holder.controller) == SeatOutcome::Loss).then_some(-AI_EVAL.lethal_threat),
        );
    }
    Some(Some(gain_since(&after, before, holder.controller, since)))
}

/// R2477000, R2565000, R2689000: one firing of each turn hook of `owner`'s field or backrow card
/// `instance_id` on sandbox `before` (R923000), each alone: (start- plus end-of-turn prices,
/// start-of-the-opponent's-turn price). `None`: counter spent; `Some(None)`: none priced.
fn turn_hook_probe(
    before: &GameState,
    owner: PlayerId,
    instance_id: &str,
    since: &Prices,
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
        if let Some(price) = hook_firing_price(before, &holder, hook, since, counter)? {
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

/// R2477000, R2565000, R2689000: `turn_hook_probe` for a hand Field Spell or Unit of `seat`'s, placed first
/// R7391001: a probe's (own, opponent's-turn) price.
type HookPrices = (f64, f64);

/// (R923001), a GIGA one at a play's anchor (R5309000); no room or anchor prices nothing.
fn spawned_turn_hook_probe(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    since: &Prices,
    counter: &dyn NodeCounter,
    chains: &dyn NodeCounter,
) -> Option<Option<(HookPrices, Vec<f64>)>> {
    let Some((placed, spawned)) = spawn_hand_card(world, seat, card, counter)? else {
        return Some(None);
    };
    // A Field Spell is no yard: `yard_probe` takes no node for it and adds nothing to its price.
    let Some(price) = turn_and_yard_probe(&placed, seat, &spawned.id, since, counter)? else {
        return Some(None);
    };
    Some(Some((
        price,
        chained_firings(&placed, seat, &spawned.id, since, AI_STAY_FIRING_PROBES, chains),
    )))
}

/// R7981005: whether hand card `card` is priced zone by zone (`lane_hook_probes`): a Field Spell whose
/// hook reads where it stands (`is_lane_hook`) that does not enter GIGA (R3546002), whose zone its play names.
fn probes_by_lane(world: &GameState, card: &CardInstance) -> bool {
    is_lane_hook(&card.def_id)
        && card_type_of_face(world, &card.def_id, card.radiant) == CardType::FieldSpell
        && !giga::enters_giga(world, card)
}

/// R7981005, R10126000: the nodes `AI_TURN_HOOK_PROBE_NODES` grows by for hand card `card`.
fn lane_hook_nodes(world: &GameState, card: &CardInstance) -> usize {
    if !probes_by_lane(world, card) {
        0
    } else if is_lane_unit_hook(&card.def_id) {
        AI_LANE_UNIT_HOOK_PROBE_NODES
    } else {
        AI_LANE_HOOK_PROBE_NODES
    }
}

/// R10126000: whether an active Unit of `seat`'s covers `lane` or a lane beside it, in either row (R3556002).
fn reaches_a_unit(world: &GameState, seat: PlayerId, lane: i32) -> bool {
    active_units_of(world, seat)
        .into_iter()
        .any(|unit| giga::lanes_of(unit).iter().any(|held| (held - lane).abs() <= 1))
}

/// R7981005, R10126000: hand card `card` of `seat`'s whose turn hook reads where it stands (`is_lane_hook`),
/// set in each open backrow zone of the seat's where that hook finds something and probed there as
/// `spawned_turn_hook_probe` probes the first entry zone, each price keyed by its lane (`key` the card's own).
/// For VG #30 Thieves Gloves that is a zone with a card beside it (R5865704), for S+ #40 Mender one that
/// `reaches_a_unit`; any other zone is left unpriced, so the card reads no hook in it. Mender's is chained
/// (`AI_LANE_UNIT_HOOK_FIRINGS`), as a heal leaves the next firing nothing to do; the Gloves' is not
/// (R7391001). With whether the counter refused, which ends the walk.
fn lane_hook_probes(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    key: &TurnHookPrice,
    since: &Prices,
    counter: &dyn NodeCounter,
) -> (Vec<TurnHookPrice>, bool) {
    let backrow = slots_of(seat, Row::Backrow);
    let beside_taken = |slot: &jackioh_engine::ZoneSlot| {
        backrow
            .iter()
            .any(|other| (other.lane - slot.lane).abs() == 1 && card_at(world, *other).is_some())
    };
    let reads_units = is_lane_unit_hook(&card.def_id);
    let acts_in = |slot: &jackioh_engine::ZoneSlot| {
        if reads_units {
            reaches_a_unit(world, seat, slot.lane)
        } else {
            beside_taken(slot)
        }
    };
    let mut priced = Vec::new();
    for slot in backrow
        .iter()
        .filter(|slot| is_open(world, **slot) && acts_in(slot))
    {
        let Some(placed) = spawn_at(world, seat, card, *slot, counter) else {
            return (priced, true);
        };
        let Some((placed, spawned)) = placed else {
            continue;
        };
        let Some(price) = turn_and_yard_probe(&placed, seat, &spawned.id, since, counter) else {
            return (priced, true);
        };
        if let Some((price, opponent_turn)) = price {
            priced.push(TurnHookPrice {
                price,
                opponent_turn,
                later: if reads_units && price != 0.0 {
                    chained_firings(
                        &placed,
                        seat,
                        &spawned.id,
                        since,
                        AI_LANE_UNIT_HOOK_FIRINGS,
                        counter,
                    )
                } else {
                    Vec::new()
                },
                lane: Some(slot.lane),
                ..key.clone()
            });
        }
    }
    (priced, false)
}

/// R3575402: whether `card` is a shipyard (`StaticFlags.starship_yard`, R3539004): a hull fusing in a random
/// Starship Piece at each of its controller's turn starts while Dormant.
pub(crate) fn is_shipyard(state: &GameState, card: &CardInstance) -> bool {
    flags_of(state, card).starship_yard == Some(true)
}

/// R3575402: whether `card` is a shipyard lying Dormant as a Starship on the field, which
/// `yard_at_turn_start` fuses a piece into at its controller's next turn start.
fn yard_fires(state: &GameState, card: &CardInstance) -> bool {
    is_dormant_starship(card) && is_shipyard(state, card)
}

/// R3575402, R3539004: one turn start's fuse of a random Starship Piece into `owner`'s shipyard `instance_id`
/// on sandbox `before` (R923000): `owner`'s evaluation's rise over the engine's yard step
/// (`yard_at_turn_start`), shared among its shipyards; R5868000: the mean of `AI_YARD_PROBES` chained
/// fuses that settle. A node each; `None`: counter refused the first; `Some(None)`: none.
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
    let base = evaluate(before, owner, NextSwing::Enemy, &AI_EVAL);
    let mut start = before.clone();
    let (mut total, mut settled) = (0.0, 0_usize);
    for probe in 0..AI_YARD_PROBES.max(1) {
        let Some(fused) = settled_once(&start, counter, |sink| yard_at_turn_start(sink, owner)) else {
            if probe == 0 {
                return None;
            }
            break;
        };
        let Some(after) = fused else {
            break;
        };
        total += evaluate(&after, owner, NextSwing::Enemy, &AI_EVAL) - base;
        settled += 1;
        if after.rng_cursor == start.rng_cursor {
            break;
        }
        start.rng_cursor = after.rng_cursor;
    }
    Some((settled > 0).then_some(total / settled as f64 / yards.len() as f64))
}

/// R2477000, R3575402: `turn_hook_probe` plus `yard_probe` on the start- and end-of-turn price: a shipyard's
/// "Start of turn: Fuse a random Starship Piece into this" is an engine step, not a hook, yet its own turn
/// text. `None`: counter spent; `Some(None)`: neither priced.
fn turn_and_yard_probe(
    before: &GameState,
    owner: PlayerId,
    instance_id: &str,
    since: &Prices,
    counter: &dyn NodeCounter,
) -> Option<Option<(f64, f64)>> {
    let hooks = turn_hook_probe(before, owner, instance_id, since, counter)?;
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
/// (`Prices`), probed on `world` (R185), each card once per controller and per set of granted End of turn
/// abilities (`TurnHookPrice::is_for`): the seat's field and backrow cards with a turn hook (`TURN_HOOKS` or
/// a granted End of turn, R5237006), the enemy's units and readable backrow cards as their controller's, then
/// each such hand Field Spell or Unit (R923001), sharing its board copy's price (a hand card holds no grants,
/// R78). As `death_prices`, within `AI_TURN_HOOK_PROBE_NODES`.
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
    let summoned = summoned_field_spells(world, seat);
    if candidates.is_empty() && summoned.is_empty() {
        return Vec::new();
    }
    let sandbox = sandbox_copy(world);
    let yards = candidates
        .iter()
        .filter(|(_, _, card, _)| is_shipyard(world, card))
        .count();
    // R7981005, R10126000: each hand card whose hook reads where it stands is priced in each zone it can take.
    let lane_nodes: usize = candidates
        .iter()
        .filter(|(_, _, _, in_hand)| *in_hand)
        .map(|(_, _, card, _)| lane_hook_nodes(world, card))
        .sum();
    let probes = create_sub_counter(
        counter,
        AI_TURN_HOOK_PROBE_NODES + yards * (AI_YARD_PROBES.max(1) - 1) + lane_nodes,
    );
    let chains = create_sub_counter(counter, AI_STAY_FIRING_PROBE_NODES);
    let since = Prices::created_only(world, seat);
    let mut priced = Vec::new();
    for (key, owner, card, in_hand) in candidates {
        if in_hand && probes_by_lane(world, card) {
            let (lanes, refused) = lane_hook_probes(&sandbox, seat, card, &key, &since, &probes);
            priced.extend(lanes.into_iter().map(|entry| TurnHookPrice {
                priced_on: (world.turn, world.active),
                ..entry
            }));
            if refused {
                break;
            }
            continue;
        }
        let probed = if in_hand {
            spawned_turn_hook_probe(&sandbox, seat, card, &since, &probes, &chains)
        } else {
            turn_and_yard_probe(&sandbox, owner, &card.id, &since, &probes).map(|price| {
                price.map(|price| {
                    (
                        price,
                        chained_firings(&sandbox, owner, &card.id, &since, AI_STAY_FIRING_PROBES, &chains),
                    )
                })
            })
        };
        match probed {
            None => break,
            Some(None) => {}
            Some(Some(((price, opponent_turn), later))) => priced.push(TurnHookPrice {
                price,
                opponent_turn,
                later,
                priced_on: (world.turn, world.active),
                ..key
            }),
        }
    }
    // R7391000: then each Field Spell a hand card's text summons, set as a hand one is.
    for def_id in summoned {
        if priced
            .iter()
            .any(|entry: &TurnHookPrice| entry.def_id == def_id && entry.controller == seat)
        {
            continue;
        }
        let Some(placed) = spawn_ref_field_spell(&sandbox, seat, &def_id, &probes) else {
            break;
        };
        let Some((placed, spawned)) = placed else {
            continue;
        };
        let Some(price) = turn_and_yard_probe(&placed, seat, &spawned.id, &since, &probes) else {
            break;
        };
        if let Some((price, opponent_turn)) = price {
            priced.push(TurnHookPrice {
                price,
                opponent_turn,
                later: chained_firings(&placed, seat, &spawned.id, &since, AI_STAY_FIRING_PROBES, &chains),
                priced_on: (world.turn, world.active),
                ..TurnHookPrice::key(&spawned)
            });
        }
    }
    priced
}

/// The rest-of-game effects each player holds, `first`'s first: the holder, the modifier and its resume.
fn held_effects_of(
    state: &GameState,
    first: PlayerId,
) -> impl Iterator<Item = (PlayerId, &PlayerModifier, &Resume)> {
    [first, first.opponent()].into_iter().flat_map(move |holder| {
        state.players[holder]
            .mods
            .iter()
            .filter_map(move |held| match &held.kind {
                ModifierKind::StartOfTurnEffect { resume, .. } => Some((holder, held, resume)),
                _ => None,
            })
    })
}

/// R9127000: whether a held effect of `def_id` is priced by a probe at all, by the card it is (R9157000).
fn prices_held_effect(def_id: &str) -> bool {
    !AI_UNPRICED_HELD_EFFECTS.contains(&identity_of(def_id))
}

/// R9127000: what one firing of `holder`'s effect `resume` gives it on sandbox `before`: the median of up to
/// `AI_HELD_EFFECT_SAMPLES` firings, each re-entered as the engine does (`turn::run_due_entry`) with the
/// random cursor where the last left it, one when nothing was drawn. Its holder's turn is counted first, as
/// S+ #82 and Training Grounds #39 fire on none of the turn they were made. `None`: counter refused the
/// first; `Some(None)`: no firing settled, or the median is 0 (a full board today is not one for the game).
fn held_effect_probe(
    before: &GameState,
    holder: PlayerId,
    resume: &Resume,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let mut start = before.clone();
    start.players[holder].turns_started += 1;
    if alternate_turns(&start.players[holder], resume).is_some_and(|since| since.rem_euclid(2) == 0) {
        start.players[holder].turns_started += 1;
    }
    let mut gains: Vec<f64> = Vec::new();
    for sample in 0..AI_HELD_EFFECT_SAMPLES {
        let fired = settled_raw(&start, counter, true, |sink| {
            run_resume(
                sink,
                resume,
                ResumeOptions {
                    controller: Some(holder),
                    mark: Some(HookKind::Delayed),
                    ..ResumeOptions::default()
                },
            );
        });
        let Some(fired) = fired else {
            if sample == 0 {
                return None;
            }
            break;
        };
        // A panic leaves no cursor to go on from.
        let Some(after) = fired else {
            break;
        };
        if after.pending.is_none() && after.result.is_none() {
            gains.push(gain_over(&after, &start, holder));
        }
        if after.rng_cursor == start.rng_cursor {
            break;
        }
        start.rng_cursor = after.rng_cursor;
    }
    Some(median(gains).filter(|price| *price != 0.0))
}

/// The middle of `values`, or the mean of the middle two; `None` for none.
fn median(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    let upper = *values.get(values.len() / 2)?;
    let lower = values[(values.len() - 1) / 2];
    Some(f64::midpoint(lower, upper))
}

/// R9127000: the held-effect prices a decision of `seat`'s passes (`Prices`), probed on `world` (R185): each
/// distinct effect either player holds, then what each castable `AI_HELD_EFFECT_CARDS` card of the seat's
/// hand would start, cast first by its first legal play, unless its face's effect is held already. Never the
/// enemy's hand. Within `AI_HELD_EFFECT_PROBE_NODES`; with nothing to probe, no node.
pub fn held_effect_prices(
    world: &GameState,
    seat: PlayerId,
    counter: &dyn NodeCounter,
) -> Vec<HeldEffectPrice> {
    if AI_EVAL.start_of_turn_effect == 0.0
        || AI_EVAL.stay_turn_share == 0.0
        || world.pending.is_some()
        || world.result.is_some()
    {
        return Vec::new();
    }
    let mut held: Vec<(PlayerId, &Resume)> = Vec::new();
    for (holder, _, resume) in held_effects_of(world, seat) {
        let seen = held
            .iter()
            .any(|(of, kept)| held_effect_price(*of, kept, 0.0).is_for(holder, resume));
        if prices_held_effect(&resume.def_id) && !seen {
            held.push((holder, resume));
        }
    }
    let mut starters: Vec<&CardInstance> = Vec::new();
    for card in &world.players[seat].hand {
        let same_face = |def_id: &str, radiant: bool| card.def_id == def_id && card.radiant == radiant;
        if AI_HELD_EFFECT_CARDS.contains(&identity_of(&card.def_id))
            && !starters.iter().any(|kept| same_face(&kept.def_id, kept.radiant))
            && !held
                .iter()
                .any(|(of, resume)| *of == seat && same_face(&resume.def_id, resume.radiant))
        {
            starters.push(card);
        }
    }
    let legal = if starters.is_empty() {
        Vec::new()
    } else {
        legal_actions(world, seat)
    };
    let plays: Vec<&ActionBody> = starters
        .iter()
        .filter_map(|card| {
            legal.iter().find(|action| {
                matches!(
                    action,
                    ActionBody::Play { instance_id, face_down: None, .. } if *instance_id == card.id
                )
            })
        })
        .collect();
    if held.is_empty() && plays.is_empty() {
        return Vec::new();
    }
    let sandbox = sandbox_copy(world);
    let probes = create_sub_counter(counter, AI_HELD_EFFECT_PROBE_NODES);
    let mut priced: Vec<HeldEffectPrice> = Vec::new();
    for (holder, resume) in held {
        match held_effect_probe(&sandbox, holder, resume, &probes) {
            None => return priced,
            Some(None) => {}
            Some(Some(price)) => priced.push(held_effect_price(holder, resume, price)),
        }
    }
    for play in plays {
        let Some(cast) = play_probe(&sandbox, seat, play, &probes) else {
            return priced;
        };
        let Some(cast) = cast else {
            continue;
        };
        for (holder, started, resume) in held_effects_of(&cast, seat) {
            let known = sandbox.players[holder]
                .mods
                .iter()
                .any(|old| old.id == started.id)
                || priced.iter().any(|entry| entry.is_for(holder, resume));
            if known || !prices_held_effect(&resume.def_id) {
                continue;
            }
            match held_effect_probe(&cast, holder, resume, &probes) {
                None => return priced,
                Some(None) => {}
                Some(Some(price)) => priced.push(held_effect_price(holder, resume, price)),
            }
        }
    }
    priced
}

fn held_effect_price(holder: PlayerId, resume: &Resume, price: f64) -> HeldEffectPrice {
    HeldEffectPrice {
        holder,
        def_id: resume.def_id.clone(),
        radiant: resume.radiant,
        hook: resume.hook.clone(),
        step: resume.step.clone(),
        price,
    }
}

/// R7391000: the Field Spells with a turn hook that a card in `seat`'s hand names in its `refs`, each once.
fn summoned_field_spells(world: &GameState, seat: PlayerId) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for card in &world.players[seat].hand {
        let refs = find_def(Some(world), &card.def_id).and_then(|def| def.refs.clone());
        for def_id in refs.into_iter().flatten() {
            let hooked = find_def(Some(world), &def_id).is_some_and(|def| def.type_ == CardType::FieldSpell)
                && script_has_turn_hook(world, &def_id);
            if hooked && !found.contains(&def_id) {
                found.push(def_id);
            }
        }
    }
    found
}

/// R7391000: whether `def_id`'s base face has a turn hook.
fn script_has_turn_hook(world: &GameState, def_id: &str) -> bool {
    let script = scripts_for(world, def_id).base;
    script.start_of_turn.is_some() || script.end_of_turn.is_some() || script.start_of_opponent_turn.is_some()
}

/// R7391000: a fresh `def_id` of `seat`'s set where a play would go (`first_entry_zone`). `None`: counter
/// refused; `Some(None)`: a full backrow or a refused tool.
fn spawn_ref_field_spell(
    world: &GameState,
    seat: PlayerId,
    def_id: &str,
    counter: &dyn NodeCounter,
) -> Option<Option<(GameState, CardInstance)>> {
    let Some(slot) = first_entry_zone(world, seat, Row::Backrow) else {
        return Some(None);
    };
    let spawn = SandboxOp::Spawn {
        player: seat,
        def_id: def_id.to_string(),
        radiant: None,
        to: SpawnZone::Field {
            row: slot.row,
            lane: slot.lane,
        },
    };
    let Some(placed) = sandbox_step(world, seat, spawn, counter)? else {
        return Some(None);
    };
    Some(card_at(&placed, slot).cloned().map(|card| (placed, card)))
}

/// R7391001: a staying card's firings after the first, chained, `firings` at most in all; empty when
/// its second repeats its first (within `AI_STAY_FIRING_REPEAT`), for a chance card or a spent counter.
fn chained_firings(
    before: &GameState,
    owner: PlayerId,
    instance_id: &str,
    since: &Prices,
    firings: usize,
    counter: &dyn NodeCounter,
) -> Vec<f64> {
    let Some(card) = find_instance(before, instance_id) else {
        return Vec::new();
    };
    if !stays_on_field(before, card) || rolled_odds(before, card).is_some() {
        return Vec::new();
    }
    let mut state = before.clone();
    let mut gains = Vec::new();
    for _ in 0..firings {
        let Some(after) = fire_turn_hooks(&state, owner, instance_id, counter) else {
            break;
        };
        gains.push(gain_since(&after, &state, owner, since));
        let stays = find_instance(&after, instance_id).is_some_and(|card| card.zone.z() == ZoneName::Field);
        state = after;
        if !stays {
            gains.push(0.0);
            break;
        }
        if let [first, second] = gains[..]
            && (second - first).abs() <= AI_STAY_FIRING_REPEAT
        {
            return Vec::new();
        }
    }
    gains.into_iter().skip(1).collect()
}

/// R7391001: `before` after one firing of each start- and end-of-turn hook of `instance_id`, in turn; `None`
/// when none fires, the counter is spent or a firing fails.
fn fire_turn_hooks(
    before: &GameState,
    owner: PlayerId,
    instance_id: &str,
    counter: &dyn NodeCounter,
) -> Option<GameState> {
    let mut state: Option<GameState> = None;
    for hook in [HookName::StartOfTurn, HookName::EndOfTurn] {
        let current = state.as_ref().unwrap_or(before);
        let Some(holder) = trigger_holders_with_hook(current, hook, Some(owner))
            .into_iter()
            .find(|holder| holder.card.id == instance_id)
        else {
            continue;
        };
        if hook == HookName::StartOfTurn && !probe_fires_start(counter, current, &holder) {
            continue;
        }
        let after = settled_once(current, counter, |sink| {
            queue_hook(sink, &holder, hook);
        })??;
        state = Some(after);
    }
    state
}

/// R2564000: `before` after `player` ends its turn (one node, `simulate`, answering the other seat's
/// prompts), when that reaches the other player's main phase with no prompt open, the game on. `None`:
/// counter spent; `Some(None)`: a failed turn end or anything else.
fn next_turn(before: &GameState, player: PlayerId, counter: &dyn NodeCounter) -> Option<Option<GameState>> {
    let Ok(next) = simulate(before, player, &ActionBody::EndTurn, counter, Prices::NONE)? else {
        return Some(None);
    };
    Some(in_own_main(&next, player.opponent()).then_some(next))
}

fn in_own_main(state: &GameState, player: PlayerId) -> bool {
    state.pending.is_none() && state.result.is_none() && state.active == player && state.phase == Phase::Main
}

/// R2564000: what the use of `unit`'s Activate that took `turn` to `after` gives its controller (its
/// evaluation's rise plus `AI_EVAL.next_turn_mana` per net crystal gained, plus `fused`, R7405000); `None`
/// when the use prompts, ends the game, takes the card off the field, or gives nothing.
fn use_price(turn: &GameState, after: &GameState, unit: &CardInstance, fused: f64) -> Option<f64> {
    if after.pending.is_some() || after.result.is_some() {
        return None;
    }
    // R3575404: a Dormant card's one ability, its awakening (R1839002), changes the card (a shipyard's launch
    // exiles the hull for a Starship, R3539004), so the evaluation reads the card it leaves.
    let wakes = acts_to_awaken(turn, unit);
    if !wakes && !find_instance(after, &unit.id).is_some_and(|card| card.zone.z() == ZoneName::Field) {
        return None;
    }
    let price = gain_over(after, turn, unit.controller) + fused;
    (price > 0.0).then_some(price)
}

/// R7405000: what the text a use fused into Field Spell `unit` brings on `after`: one firing of each of its
/// turn hooks (`turn_hook_probe`) and one use of its Activate (`answered_activation`). `Some(None)` when the
/// use left the definition alone; `None`: counter spent.
fn fused_text_price(
    after: &GameState,
    unit: &CardInstance,
    hidden: &IndexSet<String>,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    if after.pending.is_some() || after.result.is_some() {
        return Some(None);
    }
    let Some(card) = find_instance(after, &unit.id)
        .filter(|card| card.def_id != unit.def_id && stays_on_field(after, card))
        .cloned()
    else {
        return Some(None);
    };
    let hooks = turn_hook_probe(after, card.controller, &card.id, Prices::NONE, counter)?
        .map_or(0.0, |(own, opponent)| own + opponent);
    let uses: Vec<ActionBody> = legal_actions(after, card.controller)
        .into_iter()
        .filter(
            |action| matches!(action, ActionBody::Activate { instance_id, .. } if *instance_id == card.id),
        )
        .collect();
    let used = if uses.is_empty() {
        0.0
    } else {
        match answered_activation(
            after,
            card.controller.opponent(),
            &uses,
            hidden,
            counter,
            Prices::NONE,
        ) {
            Known::Cut => return None,
            Known::Nothing => 0.0,
            Known::Played(next) => use_price(after, &next, &card, 0.0).unwrap_or(0.0),
        }
    };
    Some(Some(hooks + used))
}

/// R7405000: the best of `uses` of Field Spell `unit` on `turn` that fuses a definition into it, its own
/// prompt answered (R5678000), by `use_price` with `fused_text_price`, for a use `answered_activation` left
/// unplayed for its rise alone. `None`: counter spent; `Some(None)`: none fused.
fn fused_use_price(
    turn: &GameState,
    unit: &CardInstance,
    uses: &[ActionBody],
    hidden: &IndexSet<String>,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let controller = unit.controller;
    let mut best: Option<f64> = None;
    for action in uses {
        let Ok(next) = simulate(turn, controller, action, counter, Prices::NONE)? else {
            continue;
        };
        let own_prompt = next
            .pending
            .as_ref()
            .is_some_and(|pending| pending.player_id == controller);
        let next = if own_prompt {
            match best_auto_answer(
                &next,
                controller,
                AnswersTried::Drawn,
                counter,
                "probe",
                Prices::NONE,
            )? {
                Ok(answered) => answered,
                Err(_) => continue,
            }
        } else {
            next
        };
        let Some(fused) = fused_text_price(&next, unit, hidden, counter)? else {
            continue;
        };
        if let Some(price) = use_price(turn, &next, unit, fused) {
            best = Some(best.map_or(price, |kept: f64| kept.max(price)));
        }
    }
    Some(best)
}

/// R2564000, R2603000: prices into `priced` the best use of each of `controller`'s `activate_sources` on
/// `turn`, the start of its turn, as the opponent's reply tries them (`visible_activation`: acting face-up,
/// none of `hidden`), each card once, a use's own Discover at its best answer (R5678000). `false` when the
/// counter is spent.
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
        // R7405000: a Field Spell's Activate that prompts may fuse a definition into it.
        let fusing = stays_on_field(turn, unit) && !script_of(turn, unit).resume.is_empty();
        // R7485000: a card that prints a `chance` is tried at a miss and at a hit, each use priced (a use that
        // gives nothing counts 0) and counted at its odds (R7388000); any other once, as it stands.
        let trials = match rolled_odds(turn, unit) {
            Some(odds) => vec![(1.0 - odds, Some(0)), (odds, Some(PERCENT))],
            None => vec![(1.0, None)],
        };
        let mut blended = 0.0;
        for (weight, percent) in trials {
            let mut tuned;
            let at = match percent {
                Some(percent) => {
                    tuned = turn.clone();
                    if let Some(card) = find_instance_mut(&mut tuned, &unit.id) {
                        card.tuning
                            .get_or_insert_with(Tuning::default)
                            .set
                            .get_or_insert_with(IndexMap::new)
                            .insert(CHANCE_KEY.to_string(), percent);
                    }
                    &tuned
                }
                None => turn,
            };
            let price =
                match answered_activation(at, controller.opponent(), &uses, hidden, counter, Prices::NONE) {
                    Known::Cut => return false,
                    Known::Nothing if fusing => match fused_use_price(at, unit, &uses, hidden, counter) {
                        None => return false,
                        Some(price) => price,
                    },
                    Known::Nothing => None,
                    Known::Played(after) => {
                        let fused = if fusing {
                            match fused_text_price(&after, unit, hidden, counter) {
                                None => return false,
                                Some(fused) => fused.unwrap_or(0.0),
                            }
                        } else {
                            0.0
                        };
                        use_price(at, &after, unit, fused)
                    }
                };
            blended += weight * price.unwrap_or(0.0);
        }
        if blended > 0.0 {
            priced.push(ActivationPrice {
                price: blended,
                ..ActivationPrice::key(unit)
            });
        }
    }
    true
}

/// R5868000: `price_uses` with the seat's shipyards marked tried, left to `yard_uses_on`'s mean.
fn price_own_uses(
    turn: &GameState,
    controller: PlayerId,
    hidden: &IndexSet<String>,
    counter: &dyn NodeCounter,
    tried: &mut Vec<ActivationPrice>,
    priced: &mut Vec<ActivationPrice>,
) -> bool {
    if AI_YARD_PROBES > 1 {
        for unit in units_on_field_of(turn, controller) {
            if is_shipyard(turn, unit) && !tried.iter().any(|key| key.is_for(unit)) {
                tried.push(ActivationPrice::key(unit));
            }
        }
    }
    price_uses(turn, controller, hidden, counter, tried, priced)
}

/// R2564000, R2603000: `player`'s cards whose Activates the probes try, in order: each unit acting on its
/// field (never a Dormant card), then each card acting face-up in its backrow, a Field Spell among them, but
/// a Unit standing there, already a unit (R1081000).
fn activate_sources(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let mut cards = acting_units_of(state, player);
    // R3575404: then each Dormant card acting for its awakening alone (`acts_to_awaken`, R1839002): a Dormant
    // Starship's launch (R1852003) and a hull's `wakesBy` ability (R3539000), left out above (R1839000).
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

/// R2564000, R2603000: whether any of `player`'s `activate_sources` has an ability to use.
fn has_activate_card(world: &GameState, player: PlayerId) -> bool {
    activate_sources(world, player)
        .into_iter()
        .any(|card| !subsystems::abilities_of(world, card).is_empty())
}

/// R2564000, R2688000: how `probe_turns` prices a player's cards at the start of its turn (`price_uses`,
/// `price_attacks`); `false` when the counter is spent.
type PriceTurn<P> =
    fn(&GameState, PlayerId, &IndexSet<String>, &dyn NodeCounter, &mut Vec<P>, &mut Vec<P>) -> bool;

/// R2564000, R2603000, R2688000: the two turns `activation_prices` and `attack_hook_prices` walk on `start`:
/// `seat` ends its turn and `price` prices the enemy's cards at its start; then, when `own` (the seat has a
/// card to price), the enemy ends it and `price_own` prices the seat's at its next start. A turn not reached
/// prices nothing, nor does any after it.
fn probe_turns<P>(
    start: &GameState,
    seat: PlayerId,
    own: bool,
    counter: &dyn NodeCounter,
    price: PriceTurn<P>,
    price_own: PriceTurn<P>,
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
        price_own(&own_turn, seat, &hidden, counter, &mut tried, &mut priced);
    }
    priced
}

/// R2564000, R2688000: the root probe `activation_prices` and `attack_hook_prices` share. Nothing is priced
/// and no node spent at a zero `weight`, at an open prompt or the game's end, outside `seat`'s main phase, or
/// when `has` holds on neither field; else `price` runs over `probe_turns` on a copy with automatic turn end
/// off (R345), within `nodes`.
fn root_prices<P>(
    world: &GameState,
    seat: PlayerId,
    counter: &dyn NodeCounter,
    weight: f64,
    has: fn(&GameState, PlayerId) -> bool,
    nodes: usize,
    price: PriceTurn<P>,
) -> Vec<P> {
    let Some((start, own)) = root_walk(world, seat, weight, has) else {
        return Vec::new();
    };
    let probes = create_sub_counter(counter, nodes);
    probe_turns(&start, seat, own, &probes, price, price)
}

/// `root_prices`' gate: its start and whether the seat has a card to price.
fn root_walk(
    world: &GameState,
    seat: PlayerId,
    weight: f64,
    has: fn(&GameState, PlayerId) -> bool,
) -> Option<(GameState, bool)> {
    if weight == 0.0 || !in_own_main(world, seat) {
        return None;
    }
    let own = has(world, seat);
    if !own && !has(world, seat.opponent()) {
        return None;
    }
    Some((held_copy(world), own))
}

/// R2564000, R2603000: the activation prices a decision of `seat`'s passes (`Prices`), probed on `world`
/// (R185): one use of the Activate of each unit or face-up backrow card acting on either side, each once, the
/// enemy's at its next turn start and the seat's at its own (`probe_turns`), as `death_prices` otherwise,
/// within `AI_ACTIVATION_PROBE_NODES`.
pub fn activation_prices(
    world: &GameState,
    seat: PlayerId,
    counter: &dyn NodeCounter,
) -> Vec<ActivationPrice> {
    let mut priced = match root_walk(world, seat, AI_EVAL.activation, has_activate_card) {
        Some((start, own)) => {
            let probes = create_sub_counter(counter, AI_ACTIVATION_PROBE_NODES);
            probe_turns(&start, seat, own, &probes, price_uses, price_own_uses)
        }
        None => Vec::new(),
    };
    rekeyed_activation_prices(world, seat, counter, &mut priced);
    priced
}

/// R3575400, R923001: adds to `priced` one use of the Activate of each unpriced Unit and Field Spell with one
/// in `seat`'s own hand (never the enemy's), as `probe_turns` prices a field card: spawned where a play would
/// put it on a sandbox copy, both players end a turn (`next_turn`), and its uses are tried at the seat's next
/// start. Gated as `root_prices` by the `activation` weight, within `AI_HAND_ACTIVATION_PROBE_NODES`.
fn rekeyed_activation_prices(
    world: &GameState,
    seat: PlayerId,
    counter: &dyn NodeCounter,
    priced: &mut Vec<ActivationPrice>,
) {
    if AI_EVAL.activation == 0.0 || !in_own_main(world, seat) {
        return;
    }
    // R3575404: the seat's own Dormant cards acting for their awakening, whose definition the two turns may
    // change (a shipyard fuses a piece in, R3539004), then R3575400's hand cards: priced here, not under
    // `price_uses`'s key, since the decision's lines hold the card as it stands now.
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
    let yards = cards.iter().filter(|card| is_shipyard(world, card)).count();
    let probes = create_sub_counter(
        counter,
        AI_HAND_ACTIVATION_PROBE_NODES + yards * (AI_YARD_PROBES.max(1) - 1) * AI_YARD_LAUNCH_PROBE_NODES,
    );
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
        let probed = if is_shipyard(world, card) {
            yard_uses_on(&placed, seat, &unit.id, &hidden, &probes)
        } else {
            uses_two_turns_on(&placed, seat, &unit.id, &hidden, &probes)
        };
        let Some((price, cut)) = probed else {
            return;
        };
        // R3575400: keyed by the card as the seat would play it, its own definition, never the one the two
        // turns made of it (a shipyard that fused a piece in, R3539004). A line whose reply runs the seat's
        // turn start holds that fused card, which reads this entry through its hull (`priced_entry`,
        // R5156000).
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

/// Two turn ends on from `from`, then the uses of card `id` alone (the seat's others marked tried): their
/// best price, if any, and whether the probes ran out pricing them. `None` when they ran out on the way; no
/// price and no cut where a turn would not end.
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

/// R5868000: `uses_two_turns_on` for a shipyard over `AI_YARD_PROBES` chained probes, the mean of their best
/// prices (none counting 0); a later probe cut short is left out.
fn yard_uses_on(
    from: &GameState,
    seat: PlayerId,
    id: &str,
    hidden: &IndexSet<String>,
    probes: &dyn NodeCounter,
) -> Option<(Option<f64>, bool)> {
    let mut start = from.clone();
    let (mut total, mut reached, mut priced) = (0.0, 0_usize, false);
    let mean = |total: f64, reached: usize, priced: bool| priced.then_some(total / reached as f64);
    for probe in 0..AI_YARD_PROBES.max(1) {
        let turns = match next_turn(&start, seat, probes) {
            None => None,
            Some(None) => Some(None),
            Some(Some(enemy_turn)) => next_turn(&enemy_turn, seat.opponent(), probes),
        };
        let own_turn = match turns {
            None if probe == 0 => return None,
            None => return Some((mean(total, reached, priced), true)),
            Some(None) => break,
            Some(Some(own_turn)) => own_turn,
        };
        let mut tried: Vec<ActivationPrice> = activate_sources(&own_turn, seat)
            .into_iter()
            .filter(|other| other.id != id)
            .map(ActivationPrice::key)
            .collect();
        let mut fresh: Vec<ActivationPrice> = Vec::new();
        let cut = !price_uses(&own_turn, seat, hidden, probes, &mut tried, &mut fresh);
        if cut && probe > 0 {
            return Some((mean(total, reached, priced), true));
        }
        reached += 1;
        if let Some(best) = fresh.into_iter().map(|entry| entry.price).reduce(f64::max) {
            total += best;
            priced = true;
        }
        if cut {
            return Some((mean(total, reached, priced), true));
        }
        if own_turn.rng_cursor == start.rng_cursor {
            break;
        }
        start.rng_cursor = own_turn.rng_cursor;
    }
    Some((mean(total, reached, priced), false))
}

/// R4197000: the card `seat`'s own open prompt resumes on (`resume.instance_id`) when it is one of its
/// `activate_sources` whose face declares an Activate, as #98 Heroic Power's does while its Cry's Discover of
/// a power is open (R3134002); else `None`.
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

/// R4197000, R3575400: the activation prices a decision at `seat`'s own open prompt passes for the power each
/// answer leaves `prompt_card`, so a lasting pick reads what each power keeps giving. Each listed answer is
/// played once on a copy of `world` in `action_key` order, automatic turn end off (R345); one that reaches
/// the seat's main phase, no prompt open, the card holding a new power, is priced as R3575400 prices a hand
/// card, keyed with the power (`ActivationPrice::key`). Nothing is priced or spent at a zero `activation`
/// weight, at game over, outside the seat's main phase or at another card's prompt, nor for an answer that
/// fails, prompts, keeps the power or runs out of nodes. Within `AI_PROMPT_ACTIVATION_PROBE_NODES`.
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

/// R4811000: the keywords in `held` that `kept` lacks, entry by entry (two Armor entries are two, as §6.1
/// sums them): what a Vanilla copy of a unit loses.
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

/// R2688000, R4811000: `turn` with `unit` as its hookless twin, and the keywords granted it: Vanilla (§6.3),
/// so no attack hook or wake trigger fires (R3064000), granted its printed keywords as tuned (`face_of`) and
/// every keyword the unit holds that the copy lacks (a "your Units have X" lend among them, R1859007), so it
/// fights as itself. An already Vanilla unit is its own twin.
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

/// R2688000, R4811000: `after`, the twin's attack, with the unit's text given back before scoring: Vanilla as
/// the unit was, and the twin's granted keywords taken off, one of each, so its Brittle, lent keywords, auras
/// and set stats read alike on both sides. A twin the attack removed gets nothing back.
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

/// R2688000: what `unit`'s `attack` on `turn`, its controller's turn start, gives through its attack hooks:
/// the evaluation after it less after its hookless twin's (`with_text_back`), plus `AI_EVAL.next_turn_mana`
/// per crystal gained over the twin. Signed: a costly hook is a debt. `None`: counter spent; `Some(None)`: an
/// attack refused, prompting or ending the game.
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

/// R2688000: prices into `priced` the next attack (`probe_attack`, priced by `attack_hook_probe`, kept
/// signed, 0 included) of each of `controller`'s attack-hook units on `turn`, its turn start, none of
/// `hidden`, each card once. `false` when the counter is spent.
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

/// R2688000: the attack-hook prices a decision of `seat`'s passes (`Prices`), probed on `world` (R185): one
/// attack of each acting unit with an attack hook on either field, each once, against its hookless twin's, at
/// its controller's next turn start (`probe_turns`). As `death_prices` otherwise, within
/// `AI_ATTACK_HOOK_PROBE_NODES`.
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

/// R3064000: `before` after its Dormant card `instance_id` wakes (`awaken_card`) and `settled_after` drains
/// its trigger; one node, as in `settled_once`.
fn wake_once(before: &GameState, instance_id: &str, counter: &dyn NodeCounter) -> Option<Option<GameState>> {
    settled_once(before, counter, |sink| {
        awaken_card(sink, instance_id);
    })
}

/// R3064000: what `unit`'s awakening on sandbox `before` (R923000) gives its controller through its wake
/// trigger: the evaluation after it wakes less after its hookless twin wakes (`with_text_back`), plus
/// `AI_EVAL.next_turn_mana` per crystal gained over the twin. Signed. Two nodes; `None`: counter spent;
/// `Some(None)`: either wake unpriced.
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

/// R3064000, R923001: `awaken_probe` for hand Unit `card` of `seat`'s, placed first (`spawn_hand_unit`); one
/// not entering Dormant prices nothing.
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

/// R3064000: the awakening prices a decision of `seat`'s passes (`Prices`), on probe world `world` (R185),
/// each card once: every Dormant card with a wake trigger on the seat's field, then the enemy's (status and
/// face public) as their controller's, then each such Unit in the seat's own hand, placed first (R923001).
/// Each against its hookless twin (`awaken_probe`); as `death_prices` otherwise, within
/// `AI_AWAKEN_PROBE_NODES`.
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

/// R5247000, R923001: a fresh `AI_TRIGGER_PROBE_UNIT` spawned by `seat`'s tool for `side` onto sandbox
/// `state` where a summon would go (one node), and its id; `None`: counter spent; `Some(None)`: a full row
/// or a refused spawn.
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

/// R5247000: sandbox `state` (R923000) after the event `staged` for `unit` (a probe Unit summoned on its
/// side, probe Unit `victim` destroyed by `seat`'s tool, R923003, a probe Unit or Vanilla probe Spell cast by
/// its controller's opponent, or a hit on `unit`), its queue drained. One node plus its events' cost
/// (R4595003); `None`: counter refused; `Some(None)`: not staged (no room, victim or tool refused), a panic,
/// a prompt or game over.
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

/// R5247000: what event `staged` on sandbox `before` (R923000) gives `unit`'s controller through its text:
/// the evaluation after it less after the same event beside the hookless twin (`with_text_back`), plus
/// `gain_over`'s crystals. A death's victim is spawned first on the shared base, so what answers its arrival
/// cancels; a hit that would kill the unit is not staged. Signed. Two nodes, three for a death; `None`:
/// counter spent; `Some(None)`: not staged.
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
    // R7485000: a Unit that prints a `chance` is staged at a miss and at a hit, counted at its odds (R7388000).
    let Some(odds) = rolled_odds(base, &unit) else {
        return staged_gain(base, seat, &unit, staged, victim.as_deref(), counter);
    };
    let mut blended = 0.0;
    for (weight, percent) in [(1.0 - odds, 0), (odds, PERCENT)] {
        let mut tuned = base.clone();
        if let Some(card) = find_instance_mut(&mut tuned, &unit.id) {
            card.tuning
                .get_or_insert_with(Tuning::default)
                .set
                .get_or_insert_with(IndexMap::new)
                .insert(CHANCE_KEY.to_string(), percent);
        }
        let Some(gain) = staged_gain(&tuned, seat, &unit, staged, victim.as_deref(), counter)? else {
            return Some(None);
        };
        blended += weight * gain;
    }
    Some(Some(blended))
}

/// R5247000: `staged_price`'s one staging of `staged` on `base` as it stands: `unit`'s hooked gain over the
/// hookless twin's.
fn staged_gain(
    base: &GameState,
    seat: PlayerId,
    unit: &CardInstance,
    staged: Staged,
    victim: Option<&str>,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let Some(hooked) = stage_event(base, seat, unit, staged, victim, counter)? else {
        return Some(None);
    };
    let (twin, granted) = hookless_twin(base, unit);
    let Some(plain) = stage_event(&twin, seat, unit, staged, victim, counter)? else {
        return Some(None);
    };
    let plain = with_text_back(plain, unit, &granted);
    Some(Some(gain_over(&hooked, &plain, unit.controller)))
}

/// R5247000: what the events `unit`'s text answers give its controller on sandbox `before` (R923000):
/// `staged_events_of`, each priced on `before` alone (`staged_price`), summed; R7471000: no hit on a
/// `backrow` card. `None`: counter spent; `Some(None)`: none priced.
fn trigger_probe(
    before: &GameState,
    seat: PlayerId,
    unit: &CardInstance,
    backrow: bool,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let mut total: Option<f64> = None;
    for staged in staged_events_of(before, unit)
        .into_iter()
        .filter(|staged| !(backrow && *staged == Staged::Hit))
    {
        if let Some(price) = staged_price(before, seat, unit, staged, counter)? {
            total = Some(total.unwrap_or(0.0) + price);
        }
    }
    Some(total)
}

/// R5247000, R923001: `trigger_probe` for hand Unit `card` of `seat`'s, placed first (`spawn_hand_unit`); one
/// entering Dormant answers nothing. R7471000: a hand Field Spell set first (`spawn_hand_field_spell`), and
/// one entering Dormant priced nothing.
fn spawned_trigger_probe(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    backrow: bool,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let spawned = if backrow {
        spawn_hand_field_spell(world, seat, card, counter)?
    } else {
        spawn_hand_unit(world, seat, card, counter)?
    };
    let Some((placed, unit)) = spawned else {
        return Some(None);
    };
    if backrow && is_slumbering(&unit) {
        return Some(None);
    }
    trigger_probe(&placed, seat, &unit, backrow, counter)
}

/// R5247000: the trigger prices a decision of `seat`'s passes (`Prices`), on probe world `world` (R185), each
/// card once: every acting unit (never face-down or Dormant) on the seat's field whose text answers a staged
/// event, then the enemy's (face public) as their controller's, then each such Unit in the seat's own hand,
/// placed first (R923001); R7471000: then each `answers_from_backrow` card in the seat's backrow and the
/// enemy's, then each such Field Spell in the seat's hand, set first. Each event against the hookless twin's
/// (`trigger_probe`); as `death_prices` otherwise, within `AI_TRIGGER_PROBE_NODES`, each a real engine step
/// paid for with its trigger chain (R4595003).
pub fn trigger_prices(world: &GameState, seat: PlayerId, counter: &dyn NodeCounter) -> Vec<TriggerPrice> {
    if AI_EVAL.trigger == 0.0 || world.pending.is_some() || world.result.is_some() {
        return Vec::new();
    }
    let field = active_units_of(world, seat)
        .into_iter()
        .chain(active_units_of(world, seat.opponent()))
        .filter(|unit| has_staged_trigger(world, unit))
        .map(|unit| (unit, false, false));
    let hand_of = |kind: CardType| {
        world.players[seat]
            .hand
            .iter()
            .filter(move |card| {
                card_type_of_face(world, &card.def_id, card.radiant) == kind
                    && has_staged_trigger(world, card)
            })
            .map(move |card| (card, true, kind != CardType::Unit))
    };
    let backrow = [seat, seat.opponent()]
        .into_iter()
        .flat_map(|player| world.players[player].backrow.iter().flatten())
        .filter(|card| answers_from_backrow(world, card, seat))
        .map(|card| (card, false, true));
    let mut candidates: Vec<(TriggerPrice, &CardInstance, bool, bool)> = Vec::new();
    for (card, in_hand, from_backrow) in field
        .chain(hand_of(CardType::Unit))
        .chain(backrow)
        .chain(hand_of(CardType::FieldSpell))
    {
        if !candidates.iter().any(|(key, ..)| key.is_for(card)) {
            candidates.push((TriggerPrice::key(card), card, in_hand, from_backrow));
        }
    }
    if candidates.is_empty() {
        return Vec::new();
    }
    let sandbox = sandbox_copy(world);
    let probes = create_sub_counter(counter, AI_TRIGGER_PROBE_NODES);
    let mut priced = Vec::new();
    for (key, card, in_hand, from_backrow) in candidates {
        let probed = if in_hand {
            spawned_trigger_probe(&sandbox, seat, card, from_backrow, &probes)
        } else {
            trigger_probe(&sandbox, seat, card, from_backrow, &probes)
        };
        match probed {
            None => break,
            Some(None) => {}
            Some(Some(price)) => priced.push(TriggerPrice { price, ..key }),
        }
    }
    priced
}

/// R7404000: whether `card` is a Field Spell whose text answers a play (`cardPlayed` or `cardResolved`), which
/// R5247000's staged events cast only on the other side (Meditative #11 Double Header's copy).
fn answers_own_play(state: &GameState, card: &CardInstance) -> bool {
    !card.vanilla
        && card_type_of_face(state, &card.def_id, card.radiant) == CardType::FieldSpell
        && answers_staged(state, card, Staged::PlayedUnit)
}

/// R7404000: what its controller's first play of a turn gives it through Field Spell `card`'s text on sandbox
/// `before` (R923000): a probe Unit cast by the controller on a fresh turn's log (R213), less the same cast
/// beside the hookless twin (`with_text_back`), plus `gain_over`'s crystals. Signed. Two nodes plus the
/// casts' events (R4595003); `None`: counter spent; `Some(None)`: not staged.
fn own_play_price(before: &GameState, card: &CardInstance, counter: &dyn NodeCounter) -> Option<Option<f64>> {
    let controller = card.controller;
    let mut base = before.clone();
    base.players[controller].turn_log = TurnLog::default();
    let Some(card) = find_instance(&base, &card.id).cloned() else {
        return Some(None);
    };
    let Some(hooked) = settled_charged(&base, counter, |sink| {
        cast_probe(sink, controller, AI_TRIGGER_PROBE_UNIT, false);
    })?
    else {
        return Some(None);
    };
    let (twin, granted) = hookless_twin(&base, &card);
    let Some(plain) = settled_charged(&twin, counter, |sink| {
        cast_probe(sink, controller, AI_TRIGGER_PROBE_UNIT, false);
    })?
    else {
        return Some(None);
    };
    let plain = with_text_back(plain, &card, &granted);
    Some(Some(gain_over(&hooked, &plain, controller)))
}

/// R7404000: the play trigger prices a decision of `seat`'s passes beside `trigger_prices`, keyed as theirs,
/// on probe world `world` (R185), each card once: every acting Field Spell of the seat's whose text answers a
/// play (`answers_own_play`), then each such Field Spell in its hand it could play now, set first (R923001),
/// each priced by one own play (`own_play_price`) within `AI_PLAY_TRIGGER_PROBE_NODES`. The opponent's are
/// never probed.
pub fn play_trigger_prices(
    world: &GameState,
    seat: PlayerId,
    counter: &dyn NodeCounter,
) -> Vec<TriggerPrice> {
    if AI_EVAL.trigger == 0.0 || world.pending.is_some() || world.result.is_some() {
        return Vec::new();
    }
    let set = slots_of(seat, Row::Backrow)
        .into_iter()
        .filter_map(|slot| card_at(world, slot))
        .filter(|card| card.controller == seat && subsystems::is_acting_on_field(world, card))
        .map(|card| (card, false));
    let crystals = world.players[seat].mana.current;
    let held = world.players[seat]
        .hand
        .iter()
        .filter(|card| own_cost(world, card).is_some_and(|cost| cost <= crystals))
        .map(|card| (card, true));
    let mut candidates: Vec<(TriggerPrice, &CardInstance, bool)> = Vec::new();
    for (card, in_hand) in set.chain(held) {
        if answers_own_play(world, card) && !candidates.iter().any(|(key, _, _)| key.is_for(card)) {
            candidates.push((TriggerPrice::key(card), card, in_hand));
        }
    }
    if candidates.is_empty() {
        return Vec::new();
    }
    let sandbox = sandbox_copy(world);
    let probes = create_sub_counter(counter, AI_PLAY_TRIGGER_PROBE_NODES);
    let mut priced = Vec::new();
    for (key, card, in_hand) in candidates {
        let probed = if in_hand {
            match spawn_hand_field_spell(&sandbox, seat, card, &probes) {
                None => None,
                Some(None) => Some(None),
                Some(Some((placed, set))) => own_play_price(&placed, &set, &probes),
            }
        } else {
            own_play_price(&sandbox, card, &probes)
        };
        match probed {
            None => break,
            Some(None) => {}
            Some(Some(price)) => priced.push(TriggerPrice { price, ..key }),
        }
    }
    priced
}

/// R7404000: what Field Spell `card`'s text gives its controller's first play of a turn, by `prices`, never
/// below 0; 0 for a card that does not answer a play, and for one standing animated, which `unit_worth`
/// prices.
fn play_trigger_price(state: &GameState, card: &CardInstance, w: &EvalWeights, prices: &Prices) -> f64 {
    keyed_price(state, w.trigger, prices, &prices.play_triggers, card, || {
        answers_own_play(state, card) && animated_with_stats(state, card).is_none()
    })
    .max(0.0)
}

/// R7322000: one reveal's worth of an own face-down Trap (`trap_prices`), keyed as `ActivationPrice`.
pub type TrapPrice = ActivationPrice;

/// R7322000, R7388000: the key a card's chance roll reads (R386).
const CHANCE_KEY: &str = "chance";

/// R7322000: a chance Trap's `revealChance` key.
const REVEAL_CHANCE_KEY: &str = CHANCE_KEY;

/// R7322000: the events the root stages for a Trap of the seat's, its opponent's or on its own side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TrapEvent {
    /// An enemy probe Unit attacks (§4.2).
    Attack,
    /// The opponent casts a probe Unit (§10.5).
    PlayedUnit,
    /// The opponent casts a Vanilla probe Spell.
    PlayedSpell,
    /// A probe Unit of the seat's destroyed (R923003).
    DiedOwn,
    /// R7470000: the seat casts probe Units, one at a time.
    OwnUnit,
    /// R7470000: the seat casts Vanilla probe Spells, one at a time.
    OwnSpell,
}

impl TrapEvent {
    const ALL: [TrapEvent; 6] = [
        Self::Attack,
        Self::PlayedUnit,
        Self::PlayedSpell,
        Self::DiedOwn,
        Self::OwnUnit,
        Self::OwnSpell,
    ];

    /// R7470000: whether the seat's own casts stage it.
    fn is_own(self) -> bool {
        matches!(self, Self::OwnUnit | Self::OwnSpell)
    }

    /// The event types its staging emits.
    fn answers(self) -> &'static [GameEventType] {
        match self {
            Self::Attack => &[GameEventType::AttackDeclared],
            Self::PlayedUnit | Self::PlayedSpell | Self::OwnUnit | Self::OwnSpell => &[
                GameEventType::CardAnnounced,
                GameEventType::CardPlayed,
                GameEventType::CardResolved,
            ],
            Self::DiedOwn => &[GameEventType::Destroyed],
        }
    }
}

/// R7322000: whether `card` is a face-down Trap or Field Trap of `seat`'s (R33) whose reveal is priced: not
/// Vanilla, and not set by its Cloaked (R783006).
fn priced_trap(state: &GameState, seat: PlayerId, card: &CardInstance) -> bool {
    card.controller == seat
        && card.face_up != Some(true)
        && card.set_as.is_none()
        && !card.vanilla
        && is_trap_type(state, card)
}

/// R7322000: the `TrapEvent`s `card`'s triggers answer, in `TrapEvent::ALL`'s order.
fn trap_events_of(state: &GameState, card: &CardInstance) -> Vec<TrapEvent> {
    let triggers = &script_of(state, card).triggers;
    TrapEvent::ALL
        .into_iter()
        .filter(|event| {
            triggers.iter().any(|trigger| {
                event
                    .answers()
                    .iter()
                    .any(|answered| trigger.on.contains(answered))
            })
        })
        .collect()
}

/// R7322000, R1849009: the chance `trap` reveals on the coming turn (R7470000): 1 with no `revealChance`;
/// else its `chance` rolled again for luck (R987, R5236020), once per possible attacker for an attack Trap.
pub fn reveal_chance(state: &GameState, trap: &CardInstance) -> f64 {
    let Some(printed) = flags_of(state, trap).reveal_chance else {
        return 1.0;
    };
    let percent = declared_or(state, trap, REVEAL_CHANCE_KEY, printed).clamp(0, PERCENT);
    let chance = f64::from(percent) / f64::from(PERCENT);
    let lucky = lucky_on(state, trap) + luck_of(state, trap.controller);
    let rolls = 1 + lucky.saturating_abs();
    let hit = if lucky > 0 {
        1.0 - (1.0 - chance).powi(rolls)
    } else {
        chance.powi(rolls)
    };
    let answers_attacks = script_of(state, trap)
        .triggers
        .iter()
        .any(|trigger| trigger.on.contains(&GameEventType::AttackDeclared));
    if !answers_attacks {
        return hit;
    }
    1.0 - (1.0 - hit).powi(coming_attackers(state, trap.controller.opponent()).max(1))
}

/// R7322000: `player`'s Units that could declare an attack on its coming turn, `animating_attackers` included.
fn coming_attackers(state: &GameState, player: PlayerId) -> i32 {
    let animating = animating_attackers(&AuraTable::lazy(state), player, &AI_EVAL);
    let count = active_units_of(state, player)
        .into_iter()
        .chain(&animating)
        .filter(|unit| unit_view(state, unit).attack > 0 && !cannot_attack(state, unit))
        .count();
    i32::try_from(count).unwrap_or(i32::MAX)
}

/// R7322000: `trap` on sandbox `state` with its `chance` set to `PERCENT`, so the probe prices a reveal.
fn certain_reveal(state: &mut GameState, trap_id: &str) {
    let Some(card) = find_instance(state, trap_id) else {
        return;
    };
    if flags_of(state, card).reveal_chance.is_none()
        || !params_of(state, &card.def_id)
            .iter()
            .any(|param| param.key == REVEAL_CHANCE_KEY)
    {
        return;
    }
    if let Some(card) = find_instance_mut(state, trap_id) {
        card.tuning
            .get_or_insert_with(Tuning::default)
            .set
            .get_or_insert_with(IndexMap::new)
            .insert(REVEAL_CHANCE_KEY.to_string(), PERCENT);
    }
}

/// R7322000: whether `trap_id` stands armed on `state`: on the field, face-down.
fn armed(state: &GameState, trap_id: &str) -> bool {
    find_instance(state, trap_id)
        .is_some_and(|card| card.zone.z() == ZoneName::Field && card.face_up != Some(true))
}

/// R7322000: `state` with its open prompts answered as `tried` says, at most `most` of them.
/// `None`: counter spent; `Some(None)`: a prompt left or refused, or the game over.
fn answered_out(
    mut state: GameState,
    tried: AnswersTried,
    most: usize,
    counter: &dyn NodeCounter,
) -> Option<Option<GameState>> {
    for _ in 0..most {
        if state.result.is_some() {
            return Some(None);
        }
        let Some(answerer) = state.pending.as_ref().map(|pending| pending.player_id) else {
            return Some(Some(state));
        };
        match best_auto_answer(&state, answerer, tried, counter, "trap", Prices::NONE)? {
            Ok(next) => state = next,
            Err(_) => return Some(None),
        }
    }
    Some((state.pending.is_none() && state.result.is_none()).then_some(state))
}

/// R7322000: a probe attacker's target: `seat`'s hero where allowed, else the first `attack_targets` lists.
fn probe_attack_target(state: &GameState, attacker: &CardInstance, seat: PlayerId) -> Option<AttackTarget> {
    let hero = DamageTarget::Hero { player: seat };
    if can_attack(state, attacker, &hero) {
        return Some(hero);
    }
    attack_targets(state, attacker).into_iter().next()
}

/// R7322000: sandbox `state` after `event`, drained and answered (`answered_out`); `None` once spent.
fn stage_trap_event(
    state: &GameState,
    seat: PlayerId,
    event: TrapEvent,
    probe: Option<&str>,
    counter: &dyn NodeCounter,
) -> Option<Option<GameState>> {
    let opp = seat.opponent();
    let staged = match event {
        TrapEvent::Attack => {
            let Some(attacker) = probe.and_then(|id| find_instance(state, id)).cloned() else {
                return Some(None);
            };
            let Some(target) = probe_attack_target(state, &attacker, seat) else {
                return Some(None);
            };
            settled_raw(state, counter, true, |sink| {
                let _ = declare_attack(sink, &attacker, &target);
            })?
        }
        TrapEvent::PlayedUnit => settled_raw(state, counter, true, |sink| {
            cast_probe(sink, opp, AI_TRIGGER_PROBE_UNIT, false);
        })?,
        TrapEvent::PlayedSpell => settled_raw(state, counter, true, |sink| {
            cast_probe(sink, opp, AI_TRIGGER_PROBE_SPELL, true);
        })?,
        TrapEvent::OwnUnit => settled_raw(state, counter, true, |sink| {
            cast_probe(sink, seat, AI_TRIGGER_PROBE_UNIT, false);
        })?,
        TrapEvent::OwnSpell => settled_raw(state, counter, true, |sink| {
            cast_probe(sink, seat, AI_TRIGGER_PROBE_SPELL, true);
        })?,
        TrapEvent::DiedOwn => {
            let Some(victim) = probe else {
                return Some(None);
            };
            let destroy = SandboxOp::Destroy {
                instance_id: victim.to_string(),
            };
            if why_sandbox_refused(state, &destroy).is_err() {
                return Some(None);
            }
            settled_raw(state, counter, true, |sink| {
                // Checked above (`why_sandbox_refused`).
                let _ = apply_sandbox(sink, &destroy);
            })?
        }
    };
    match staged {
        Some(after) => answered_out(after, AnswersTried::First, AI_TRAP_PROBE_ANSWERS, counter),
        None => Some(None),
    }
}

/// R7322000: what `event` on sandbox `before` gives `seat` through `trap`'s reveal (`certain_reveal`), as
/// `gain_over` the same event with the Trap Vanilla. `None`: counter spent; `Some(None)`: no reveal.
fn trap_event_price(
    before: &GameState,
    seat: PlayerId,
    trap: &CardInstance,
    event: TrapEvent,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let (mut base, probe) = match event {
        TrapEvent::Attack | TrapEvent::DiedOwn => {
            let side = if event == TrapEvent::Attack {
                seat.opponent()
            } else {
                seat
            };
            let Some((placed, id)) = spawn_probe_unit(before, seat, side, counter)? else {
                return Some(None);
            };
            (placed, Some(id))
        }
        TrapEvent::PlayedUnit | TrapEvent::PlayedSpell | TrapEvent::OwnUnit | TrapEvent::OwnSpell => {
            (before.clone(), None)
        }
    };
    // §4.1: the attacker stands ready, as one the opponent's turn found on its field.
    if event == TrapEvent::Attack
        && let Some(attacker) = probe.as_deref().and_then(|id| find_instance_mut(&mut base, id))
    {
        attacker.summoned_turn = None;
    }
    if !armed(&base, &trap.id) {
        return Some(None);
    }
    let Some(trap) = find_instance(&base, &trap.id).cloned() else {
        return Some(None);
    };
    // R7485000: a Trap that rolls its `chance` for its effect (no `revealChance`) is staged at a miss and at a hit,
    // as `hook_firing_price` stages a turn hook (R7388000), and counted at its odds.
    let odds = flags_of(&base, &trap)
        .reveal_chance
        .is_none()
        .then(|| rolled_odds(&base, &trap))
        .flatten();
    let stagings: Vec<(f64, GameState)> = match odds {
        Some(odds) => [(1.0 - odds, 0), (odds, PERCENT)]
            .into_iter()
            .map(|(weight, percent)| {
                let mut tuned = base.clone();
                if let Some(card) = find_instance_mut(&mut tuned, &trap.id) {
                    card.tuning
                        .get_or_insert_with(Tuning::default)
                        .set
                        .get_or_insert_with(IndexMap::new)
                        .insert(CHANCE_KEY.to_string(), percent);
                }
                (weight, tuned)
            })
            .collect(),
        None => {
            let mut tuned = base.clone();
            certain_reveal(&mut tuned, &trap.id);
            vec![(1.0, tuned)]
        }
    };
    // R7992000: a second enemy Unit cast while the first left it armed; the twin takes as many.
    let most = if event == TrapEvent::PlayedUnit {
        AI_TRAP_PROBE_ENEMY_UNIT_PLAYS.max(1)
    } else {
        1
    };
    let mut hooked = Vec::with_capacity(stagings.len());
    for (weight, tuned) in &stagings {
        let mut staged = tuned.clone();
        let mut casts = 0;
        while casts < most {
            let Some(next) = stage_trap_event(&staged, seat, event, probe.as_deref(), counter)? else {
                return Some(None);
            };
            staged = next;
            casts += 1;
            if !armed(&staged, &trap.id) {
                break;
            }
        }
        if armed(&staged, &trap.id) {
            return Some(None);
        }
        hooked.push((*weight, staged, casts));
    }
    let (twin, granted) = hookless_twin(&base, &trap);
    let mut plains: Vec<GameState> = Vec::new();
    let mut lead = twin;
    let needed = hooked.iter().map(|(_, _, casts)| *casts).max().unwrap_or(1);
    for _ in 0..needed {
        let Some(next) = stage_trap_event(&lead, seat, event, probe.as_deref(), counter)? else {
            return Some(None);
        };
        plains.push(with_text_back(next.clone(), &trap, &granted));
        lead = next;
    }
    let mut total = 0.0;
    for (weight, staged, casts) in &hooked {
        let Some(plain) = plains.get(casts - 1) else {
            return Some(None);
        };
        total += weight * gain_over(staged, plain, seat);
    }
    Some(Some(total))
}

/// R7322000: a Trap's reveal prices so far, summed, and how many.
#[derive(Clone, Copy, Default)]
struct Reveals {
    total: f64,
    count: u32,
}

impl Reveals {
    fn add(&mut self, price: f64) {
        self.total += price;
        self.count += 1;
    }

    /// The mean, `None` with no reveal.
    fn mean(self) -> Option<f64> {
        (self.count > 0).then(|| self.total / f64::from(self.count))
    }
}

/// R7322000: `trap_event_price` of `trap` for each event but the seat's own casts; `None` once spent.
fn trap_probe(
    before: &GameState,
    seat: PlayerId,
    trap: &CardInstance,
    counter: &dyn NodeCounter,
) -> Option<Reveals> {
    let mut reveals = Reveals::default();
    for event in trap_events_of(before, trap) {
        if event.is_own() {
            continue;
        }
        if let Some(price) = trap_event_price(before, seat, trap, event, counter)? {
            reveals.add(price);
        }
    }
    Some(reveals)
}

/// R7322000, R923001: `trap_probe` for a Trap in `seat`'s hand, set first in its first open backrow zone, with
/// the state and the Trap it set.
fn set_trap_probe(
    world: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    counter: &dyn NodeCounter,
) -> Option<Option<(GameState, CardInstance, Reveals)>> {
    let Some(slot) = first_entry_zone(world, seat, Row::Backrow) else {
        return Some(None);
    };
    let Some((placed, set)) = spawn_at(world, seat, card, slot, counter)? else {
        return Some(None);
    };
    let reveals = trap_probe(&placed, seat, &set, counter)?;
    Some(Some((placed, set, reveals)))
}

/// R7470000: how many of `seat`'s hand cards but `trap_id`, cheapest first, its next refresh's crystals
/// pay, at most `AI_TRAP_PROBE_OWN_PLAYS`; an X cost never counts.
fn own_reach(state: &GameState, seat: PlayerId, trap_id: &str) -> usize {
    let side = &state.players[seat];
    let mut costs: Vec<i32> = side
        .hand
        .iter()
        .filter(|card| card.id != trap_id)
        .filter_map(|card| own_cost(state, card))
        .collect();
    costs.sort_unstable();
    let mut left = next_turn_crystals(side);
    let mut reach = 0;
    for cost in costs.into_iter().take(AI_TRAP_PROBE_OWN_PLAYS) {
        left -= cost.max(0);
        if left < 0 {
            break;
        }
        reach += 1;
    }
    reach
}

/// R7470000: the seat's own casts, up to `reach`, from a fresh turn's count, until one reveals `trap`: that
/// cast against the twin's, from the same lead-in; as `trap_event_price` otherwise.
fn own_event_price(
    fresh: &GameState,
    seat: PlayerId,
    trap: &CardInstance,
    event: TrapEvent,
    reach: usize,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    if !armed(fresh, &trap.id) {
        return Some(None);
    }
    let Some(trap) = find_instance(fresh, &trap.id).cloned() else {
        return Some(None);
    };
    let mut lead = fresh.clone();
    certain_reveal(&mut lead, &trap.id);
    for _ in 0..reach {
        let Some(hooked) = stage_trap_event(&lead, seat, event, None, counter)? else {
            return Some(None);
        };
        if armed(&hooked, &trap.id) {
            lead = hooked;
            continue;
        }
        if let Some(card) = find_instance_mut(&mut lead, &trap.id) {
            card.tuning.clone_from(&trap.tuning);
        }
        let (twin, granted) = hookless_twin(&lead, &trap);
        let Some(plain) = stage_trap_event(&twin, seat, event, None, counter)? else {
            return Some(None);
        };
        let plain = with_text_back(plain, &trap, &granted);
        return Some(Some(gain_over(&hooked, &plain, seat)));
    }
    Some(None)
}

/// R7470000: `own_event_price` of `trap` for each own-cast event it answers, on `before` with `seat`'s
/// turn log fresh; `None` once spent.
fn own_trap_probe(
    before: &GameState,
    seat: PlayerId,
    trap: &CardInstance,
    reach: usize,
    counter: &dyn NodeCounter,
) -> Option<Reveals> {
    let mut reveals = Reveals::default();
    let events: Vec<TrapEvent> = trap_events_of(before, trap)
        .into_iter()
        .filter(|event| event.is_own())
        .collect();
    if reach == 0 || events.is_empty() {
        return Some(reveals);
    }
    let mut fresh = before.clone();
    fresh.players[seat].turn_log = jackioh_engine::TurnLog::default();
    for event in events {
        if let Some(price) = own_event_price(&fresh, seat, trap, event, reach, counter)? {
            reveals.add(price);
        }
    }
    Some(reveals)
}

/// R7322000: the reveal prices of `seat`'s face-down Traps (`priced_trap`), then of those in hand it could set
/// now, on probe world `world` (R185), within `AI_TRAP_PROBE_NODES`. The opponent's are never probed.
/// R7470000: the seat's own casts are staged after every other event, so a spent counter keeps those.
pub fn trap_prices(world: &GameState, seat: PlayerId, counter: &dyn NodeCounter) -> Vec<TrapPrice> {
    if AI_EVAL.trap_reveal == 0.0 || world.pending.is_some() || world.result.is_some() {
        return Vec::new();
    }
    let crystals = world.players[seat].mana.current;
    let set = slots_of(seat, Row::Backrow)
        .into_iter()
        .filter_map(|slot| card_at(world, slot))
        .filter(|card| priced_trap(world, seat, card))
        .map(|card| (card, false));
    let held = world.players[seat]
        .hand
        .iter()
        .filter(|card| {
            let face = card_type_of_face(world, &card.def_id, card.radiant);
            jackioh_engine::catalog::TRAP_TYPES.contains(&face)
                && own_cost(world, card).is_some_and(|cost| cost <= crystals)
        })
        .map(|card| (card, true));
    let mut candidates: Vec<(TrapPrice, &CardInstance, bool)> = Vec::new();
    for (card, in_hand) in set.chain(held) {
        if !trap_events_of(world, card).is_empty() && !candidates.iter().any(|(key, _, _)| key.is_for(card)) {
            candidates.push((TrapPrice::key(card), card, in_hand));
        }
    }
    if candidates.is_empty() {
        return Vec::new();
    }
    let sandbox = sandbox_copy(world);
    let probes = create_sub_counter(counter, AI_TRAP_PROBE_NODES);
    let mut probed = Vec::new();
    for (key, card, in_hand) in candidates {
        let reach = own_reach(world, seat, &card.id);
        let one = if in_hand {
            set_trap_probe(&sandbox, seat, card, &probes)
                .map(|placed| placed.map(|(state, set, reveals)| (Some(state), set, reveals)))
        } else {
            trap_probe(&sandbox, seat, card, &probes).map(|reveals| Some((None, card.clone(), reveals)))
        };
        match one {
            None => break,
            Some(None) => {}
            Some(Some((state, trap, reveals))) => probed.push((key, state, trap, reach, reveals)),
        }
    }
    for (_, state, trap, reach, reveals) in &mut probed {
        let before = state.as_ref().unwrap_or(&sandbox);
        match own_trap_probe(before, seat, trap, *reach, &probes) {
            None => break,
            Some(own) => {
                reveals.total += own.total;
                reveals.count += own.count;
            }
        }
    }
    probed
        .into_iter()
        .filter_map(|(key, _, _, _, reveals)| reveals.mean().map(|price| TrapPrice { price, ..key }))
        .collect()
}

/// R7322000: `w.trap_reveal` × `card`'s root reveal price, never below 0, × `reveal_chance`; 0 for any other
/// card.
fn trap_reveal_worth(
    state: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    w: &EvalWeights,
    prices: &Prices,
) -> f64 {
    if w.trap_reveal == 0.0 || prices.traps.is_empty() || !priced_trap(state, seat, card) {
        return 0.0;
    }
    match priced_entry(state, prices, &prices.traps, card) {
        Some(entry) if entry.price > 0.0 => w.trap_reveal * entry.price * reveal_chance(state, card),
        _ => 0.0,
    }
}

/// R4648000: whether `card`'s own turn or attack text evolves it (S #91 the Propagation's Wasp, S+ #161 Space
/// Invader, S+ #T-AI-5 Lantern Distiller): no "Evolves when" and no trigger but a turn or attack hook, whose
/// prices already fire the evolution.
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

/// R4648000: the road `card` stands on toward evolving, read for `seat` on throwaway copies of `state`:
/// `ZonesFull` if its "Evolves when" holds once Vanilla copies of it fill its side's empty unit zones,
/// `FreeCards(n)` if once `seat`'s own hand gains enough (0) Cost Vanilla copies (n the free cards then held;
/// never for an enemy card, its hand hidden), `Damage` if at `PROBE_HEALTH`, else `Event` (no "Evolves when",
/// a condition already holding, or any other road).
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

/// R4648000, R1849001: `before` after its card `instance_id` evolves (`evolve_now`: the Evolve text's first
/// run inline, the multiplier's extra runs queued), drained by `settled_after`; one node, as `settled_once`.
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

/// R4648000: what one run of `unit`'s Evolve text on sandbox `before` (R923000) gives its controller, and its
/// road there (`evolve_condition` for `seat`): the evaluation's rise plus `AI_EVAL.next_turn_mana` per
/// crystal gained, split evenly over the runs its text took (1 + extra runs, R3536003). Signed. One node;
/// `None`: counter spent; `Some(None)`: unpriced.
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

/// R4648000, R923001: `evolve_probe` for hand Unit `card` of `seat`'s, placed first (`spawn_hand_unit`); one
/// that cannot evolve once placed (one that filled the row evolved on entering) prices nothing.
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

/// R4648000: the evolution prices a decision of `seat`'s passes (`Prices`), on probe world `world` (R185),
/// each card once: every acting unit on the seat's field that `can_evolve`, then the enemy's (face and
/// evolved mark public) as their controller's, then each such Unit in the seat's own hand, placed first
/// (R923001), never a card that `own_hook_evolves`. Each against the state before it (`evolve_probe`); as
/// `death_prices` otherwise, within `AI_EVOLVE_PROBE_NODES`.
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

/// R9126000: `state` with its field card `card_id` taken off, for `quest_probe`'s baseline.
fn without_card(state: &GameState, card_id: &str) -> GameState {
    let mut bare = state.clone();
    for player in PLAYER_IDS {
        let side = &mut bare.players[player];
        for zone in &mut side.backrow {
            if zone.as_ref().is_some_and(|card| card.id == card_id) {
                *zone = None;
            }
        }
        for zone in &mut side.units {
            if let Some(pile) = zone {
                pile.retain(|card| card.id != card_id);
                if pile.is_empty() {
                    *zone = None;
                }
            }
        }
    }
    bare
}

/// R9126000: the best use of `card`'s Activate on `after`, its controller's turn, where its quest's reward left
/// it. `None`: counter spent; `Some(None)`: no use, or none that gives anything.
fn earned_use_price(
    after: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    counter: &dyn NodeCounter,
) -> Option<Option<f64>> {
    let owner = card.controller;
    if !in_own_main(after, owner) {
        return Some(None);
    }
    let mut tried: Vec<ActivationPrice> = activate_sources(after, owner)
        .into_iter()
        .filter(|other| other.id != card.id)
        .map(ActivationPrice::key)
        .collect();
    let mut fresh: Vec<ActivationPrice> = Vec::new();
    let hidden = hidden_card_ids(after, seat);
    if !price_uses(after, owner, &hidden, counter, &mut tried, &mut fresh) {
        return None;
    }
    Some(fresh.into_iter().map(|entry| entry.price).reduce(f64::max))
}

/// R9126000: what the reward of `card`'s open quest `quest` gives its controller on sandbox `before`, its
/// controller's turn, prompts answered best, never below 0; and one use of the Activate it earns, already in
/// the price at `AI_EVAL.activation`. A card its own reward spends (VG #121 Cull) is off the baseline too: its
/// worth is not the reward's cost. `None`: counter spent; `Some(None)`: unpriced.
fn quest_probe(
    before: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    quest: &str,
    counter: &dyn NodeCounter,
) -> Option<Option<(f64, Option<f64>)>> {
    let Some(after) = settled_raw(before, counter, true, |sink| {
        subsystems::complete_quest(sink, &card.id, quest);
    })?
    else {
        return Some(None);
    };
    let Some(after) = answered_out(after, AnswersTried::Drawn, AI_TRAP_PROBE_ANSWERS, counter)? else {
        return Some(None);
    };
    let owner = card.controller;
    let left = find_instance(&after, &card.id).filter(|left| left.zone.z() == ZoneName::Field);
    let Some(left) = left else {
        let gain = gain_over(&after, &without_card(before, &card.id), owner);
        return Some(Some((gain.max(0.0), None)));
    };
    let gain = gain_over(&after, before, owner).max(0.0);
    let earns = AI_EVAL.activation != 0.0
        && subsystems::abilities_of(before, card).is_empty()
        && !subsystems::abilities_of(&after, left).is_empty();
    if !earns {
        return Some(Some((gain, None)));
    }
    let used = earned_use_price(&after, seat, left, counter)?;
    Some(Some((gain + AI_EVAL.activation * used.unwrap_or(0.0), used)))
}

/// R9126000: what the reward of each open quest that can stand partway (`quest_shares`) gives, on probe world
/// `world` (R185), the seat's cards first, within `AI_QUEST_PROBE_NODES`; and one use of each Activate a reward
/// earns that `known` does not price. Gated as `evolve_prices`; with no such quest it spends no node.
pub fn quest_prices(
    world: &GameState,
    seat: PlayerId,
    known: &[ActivationPrice],
    counter: &dyn NodeCounter,
) -> (Vec<QuestPrice>, Vec<ActivationPrice>) {
    let (mut priced, mut earned): (Vec<QuestPrice>, Vec<ActivationPrice>) = (Vec::new(), Vec::new());
    if AI_EVAL.quest == 0.0 || world.pending.is_some() || world.result.is_some() {
        return (priced, earned);
    }
    let mut candidates: Vec<(QuestPrice, &CardInstance)> = Vec::new();
    for player in [seat, seat.opponent()] {
        for card in quest_holders(world, player, seat) {
            for (quest, _) in quest_shares(world, card) {
                if !candidates
                    .iter()
                    .any(|(key, _)| key.is_on(card) && key.quest == quest)
                {
                    let key = QuestPrice {
                        def_id: card.def_id.clone(),
                        radiant: card.radiant,
                        controller: card.controller,
                        quest,
                        price: 0.0,
                    };
                    candidates.push((key, card));
                }
            }
        }
    }
    if candidates.is_empty() {
        return (priced, earned);
    }
    let mut sandbox = sandbox_copy(world);
    let probes = create_sub_counter(counter, AI_QUEST_PROBE_NODES);
    for (key, card) in candidates {
        // On its controller's own turn, when the reward is theirs to choose: off it the engine draws one
        // (R5710000).
        sandbox.active = key.controller;
        match quest_probe(&sandbox, seat, card, &key.quest, &probes) {
            None => break,
            Some(None) => {}
            Some(Some((price, used))) => {
                if let Some(price) = used
                    && !known.iter().chain(&earned).any(|entry| entry.is_for(card))
                {
                    earned.push(ActivationPrice {
                        price,
                        ..ActivationPrice::key(card)
                    });
                }
                priced.push(QuestPrice { price, ..key });
            }
        }
    }
    (priced, earned)
}

/// Who swings next, for the threat and pressure terms: "enemy" (default) reads a state as the end of `seat`'s
/// turn, the enemy's board attacking before `seat` can answer; "seat" as the start of `seat`'s turn, `seat`
/// attacking first.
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

/// A score for `seat` (higher is better). Pure, cheap (O(cards)), reads only public-or-sampled state. `w` is
/// AI_EVAL unless a caller brings its own (the greedy baseline's GREEDY_EVAL, which tuning never moves);
/// `prices` are the decision's.
pub fn evaluate_priced(
    state: &GameState,
    seat: PlayerId,
    next: NextSwing,
    w: &EvalWeights,
    prices: &Prices,
) -> f64 {
    if let Some(result) = &state.result {
        let turn = f64::from(state.turn);
        // R1843004: the game as it ended for this seat, so the opponent's flight is a draw here.
        return match outcome_for(result, seat) {
            SeatOutcome::Win => w.win - turn,
            SeatOutcome::Loss => -w.win + turn,
            SeatOutcome::Draw => w.drawn,
        };
    }

    // R10374000: Jlore Jlards prices no hand or library card, but both sides' Valor, Prophet and whole decks.
    if state.jlards.is_some() {
        let weights = crate::jlards::mode_weights(w);
        return score_board(&AuraTable::with_units(state), seat, next, &weights, prices)
            + crate::jlards::mode_worth(state, seat, prices);
    }

    // #8787: each Unit's view is read once for the whole evaluation; the table lives for this call alone.
    score_board(&AuraTable::with_units(state), seat, next, w, prices)
}

/// `evaluate_priced` of an unfinished game, every view through `auras`.
fn score_board(
    auras: &AuraTable<'_>,
    seat: PlayerId,
    next: NextSwing,
    w: &EvalWeights,
    prices: &Prices,
) -> f64 {
    let state = auras.state();
    let opp = seat.opponent();
    let seat_first = next == NextSwing::Seat;
    // R3793000: the player on turn still swings this turn when it is the one `next` says swings first.
    let on_turn_swings = (state.active == seat) == seat_first;
    let enemy_damage = face_threat_from(auras, opp, w, on_turn_swings);
    let our_damage = face_threat_from(auras, seat, w, on_turn_swings);
    // §13.4, R964000: `effective_life`: own HP plus the team pool in a Duos duel, the hero's health in 1v1.
    let seat_life = effective_life(state, seat);
    let opp_life = effective_life(state, opp);
    let threat_share = if seat_first { w.answerable_threat } else { 1.0 };
    // R4188000: the threat is judged against that life less what the teammate's duel will take off the pool.
    let threat_life = seat_life - prices.pool_loss_of(seat);
    // R6828000: past the cliff each point of overkill costs `overkill_per_damage` more.
    let threat = threat_share
        * (if enemy_damage >= threat_life {
            w.lethal_threat + w.overkill_per_damage * f64::from(enemy_damage - threat_life)
        } else {
            w.threat_per_damage * f64::from(enemy_damage)
        });
    // R7054000: an enemy alternative win in reach is a second cliff.
    let alt_threat = if w.alt_win_in_reach != 0.0 && alt_win_in_reach(state, opp, w) {
        threat_share * w.alt_win_in_reach
    } else {
        0.0
    };
    let pressure = if our_damage >= opp_life {
        if seat_first {
            w.lethal_on_board
        } else {
            w.lethal_pressure
        }
    } else {
        w.pressure_per_damage * f64::from(our_damage)
    };

    // §2.5: a draw at the turn cap scores nothing, so late on each point of enemy hero damage is worth more
    // than the concave hero value says.
    let span = (f64::from(TURN_CAP_PLAYER_TURNS) - w.closing_from).max(1.0);
    let progress = ((f64::from(state.turn) - w.closing_from).max(0.0) / span).min(1.0);
    let closing = w.closing_weight * progress * f64::from(starting_life(state, opp) - opp_life);

    // R3822000, R9738000: the life each hero's coming Burn, Toxic and fatigue take; the enemy's counts at the
    // race's rate too.
    let seat_ticks = coming_hero_ticks(state, seat, w);
    let opp_ticks = coming_hero_ticks(state, opp, w);
    let race = w.enemy_health * (f64::from(opp_life) - w.hero_affliction * f64::from(opp_ticks));

    let board = material(auras, seat, seat, w, prices) - material(auras, opp, seat, w, prices);

    hero_side(state, seat, seat_ticks, w) - hero_side(state, opp, opp_ticks, w) + board - threat - alt_threat
        + pressure
        + closing
        - race
        + price_rules_worth(state, seat, w)
}

#[cfg(test)]
pub(crate) mod tests {
    use jackioh_engine::playable_from_graveyard;
    use jackioh_engine::state::PlayerModifier;
    use jackioh_engine::testkit::{Value, json, scenario};

    use super::*;
    use crate::config::GREEDY_EVAL;

    /// The pinned positions that hold a plain 1v1 state.
    const PINNED: [&str; 10] = [
        include_str!("../tests/fixtures/pinned-assault-root-cut.json"),
        include_str!("../tests/fixtures/pinned-audit-hve-12-t21.json"),
        include_str!("../tests/fixtures/pinned-audit-hve-8-t12.json"),
        include_str!("../tests/fixtures/pinned-audit-mirror-26-t12.json"),
        include_str!("../tests/fixtures/pinned-autopilot-draw.json"),
        include_str!("../tests/fixtures/pinned-improve-dev-154.json"),
        include_str!("../tests/fixtures/pinned-improve-dev-200.json"),
        include_str!("../tests/fixtures/pinned-spp-1v1-t10.json"),
        include_str!("../tests/fixtures/pinned-vg-1v1-t10.json"),
        include_str!("../tests/fixtures/pinned-wide-lethal.json"),
    ];
    /// C+ #28 Nuestro hogar, nuestras tumbas, a 3/4 Taunt, Reborn.
    const REBORN_TAUNT: &str = "classicplus-028";
    /// C #73 Nurse Cleaver, a 2/4 Rush, Cleave, Lifesteal.
    const CLEAVER: &str = "classic-073";
    /// #8 Mr. Vanilla, a vanilla 4/4.
    const VANILLA: &str = "core-008";

    /// C #61 Plague Bringer Goliath, a 7/7 Rush, Trample.
    const TRAMPLER: &str = "classic-061";
    /// S #21 Moonberry, a Unit with Flashback.
    const MOONBERRY: &str = "stinkyscape-021";
    /// #5 Stockpile, a Spell.
    const STOCKPILE: &str = "core-005";
    /// C #75 Argusland: hits on its hero are halved.
    const ARGUSLAND: &str = "classic-075";
    /// C #74 Corpse Plantation: once armed, a Unit may be played from the graveyard.
    const PLANTATION: &str = "classic-074";
    /// C #90 In Too Deep: with reward L, any card may.
    const IN_TOO_DEEP: &str = "classic-090";
    /// S #152 Sanctum lends its side's graveyard Flashback.
    const SANCTUM: &str = "stinkyscape-152";

    /// Every pinned 1v1 position.
    pub(crate) fn pinned_states() -> Vec<GameState> {
        jackioh_cards::register_all();
        PINNED
            .into_iter()
            .map(|text| {
                let fixture: Value = serde_json::from_str(text).expect("a pinned fixture is JSON");
                serde_json::from_value(fixture["state"].clone()).expect("the fixture's state")
            })
            .collect()
    }

    /// #8928: both sides with a graveyard permission (p1's for Units alone, p2's for any card), a Flashback
    /// card, a halved hero of its own Armor, a Taunt and a Trample Unit, and a max mana upkeep.
    pub(crate) fn permissions_scene() -> GameState {
        let side = |permission: &str| {
            json!({
                "field": [REBORN_TAUNT, TRAMPLER, VANILLA],
                "backrow": [permission, ARGUSLAND],
                "graveyard": [STOCKPILE, MOONBERRY, VANILLA],
            })
        };
        let mut state = scenario(json!({ "p1": side(PLANTATION), "p2": side(IN_TOO_DEEP) }))
            .state()
            .clone();
        let turn = state.turn;
        for (player, key, value) in [
            (PlayerId::P1, "armed", json!(turn)),
            (
                PlayerId::P2,
                subsystems::QUEST_MEMORY_KEY,
                json!({ "auras": ["L"] }),
            ),
        ] {
            let side = &mut state.players[player];
            side.hero.armor = 2;
            side.mods.push(PlayerModifier {
                id: format!("upkeep-{player}"),
                expiry: ModifierExpiry::Never,
                kind: ModifierKind::MaxManaUpkeep {
                    amount: 1,
                    from_turn: None,
                    no_growth: None,
                },
            });
            let permission = side.backrow[0].as_mut().expect("the permission");
            permission.memory.insert(key.to_string(), value);
        }
        state
    }

    /// Each score of `state` through kept views is, to the last bit, the one that reads every view afresh.
    fn scores_alike(state: &GameState, what: &str) {
        for seat in PLAYER_IDS {
            for next in [NextSwing::Enemy, NextSwing::Seat] {
                let score = |auras: AuraTable<'_>| score_board(&auras, seat, next, &AI_EVAL, Prices::NONE);
                assert_eq!(
                    score(AuraTable::with_units(state)).to_bits(),
                    score(AuraTable::per_read(state)).to_bits(),
                    "{what}, {seat:?}, {next:?}"
                );
            }
        }
    }

    #[test]
    fn kept_views_score_as_fresh_reads_do() {
        for (n, state) in pinned_states().iter().enumerate() {
            scores_alike(state, &format!("pinned position {n}"));
        }

        // Every Unit the evaluation reads as an altered copy: a Reborn Taunt's body, a Burned attacker
        // unburned, a Dormant Unit awake and a Unit without this turn's Cleave.
        let field = json!([REBORN_TAUNT, VANILLA, VANILLA, VANILLA, CLEAVER]);
        let mut state = scenario(json!({ "p1": { "field": field }, "p2": { "field": field } }))
            .state()
            .clone();
        let turn = state.turn;
        for player in PLAYER_IDS {
            let ids: Vec<String> = units_on_field_of(&state, player)
                .into_iter()
                .map(|unit| unit.id.clone())
                .collect();
            let unit = |state: &mut GameState, at: usize, change: &dyn Fn(&mut CardInstance)| {
                change(find_instance_mut(state, &ids[at]).expect("the unit"));
            };
            unit(&mut state, 1, &|card| card.counters.burn = Some(2));
            unit(&mut state, 2, &|card| {
                card.slumber = Some(Slumber { turns: Some(1) })
            });
            unit(&mut state, 3, &|card| {
                card.turn_buff = Some(jackioh_engine::state::TurnBuff {
                    turn,
                    attack: 1,
                    keywords: vec![Keyword::Cleave],
                });
            });
            let lapsing = find_instance(&state, &ids[3]).expect("the unit");
            assert!(cleave_lapses(&AuraTable::with_units(&state), lapsing));
        }
        scores_alike(&state, "the altered copies");

        // #8928: the graveyard permissions, the hero's guards and the upkeep, each live.
        let state = permissions_scene();
        let score = |state: &GameState| evaluate(state, PlayerId::P1, NextSwing::Enemy, &AI_EVAL);
        for player in PLAYER_IDS {
            assert_eq!(jackioh_engine::damage::hero_damage_divisor(&state, player), 2);
            assert!(
                face_threat(&state, player) > 0,
                "a Trample excess reaches the hero"
            );
            let mut without = state.clone();
            without.players[player].mods.clear();
            assert_ne!(score(&state).to_bits(), score(&without).to_bits());
        }
        scores_alike(&state, "the permissions");
    }

    /// #8928: the ids `playable_in_graveyard` lists for `player`, held to `playable_from_graveyard` card by card.
    fn playable_ids(state: &GameState, player: PlayerId) -> Vec<&str> {
        let listed: Vec<&str> = playable_in_graveyard(&AuraTable::with_units(state), player)
            .into_iter()
            .map(|card| card.id.as_str())
            .collect();
        let asked: Vec<&str> = state.players[player]
            .graveyard
            .iter()
            .filter(|card| playable_from_graveyard(state, card))
            .map(|card| card.id.as_str())
            .collect();
        assert_eq!(listed, asked, "{player:?}");
        listed
    }

    #[test]
    fn the_side_helper_admits_what_playable_from_graveyard_does() {
        for state in pinned_states() {
            for player in PLAYER_IDS {
                playable_ids(&state, player);
            }
        }

        let scene = permissions_scene();
        let units: Vec<&str> = scene.players[PlayerId::P1].graveyard[1..]
            .iter()
            .map(|card| card.id.as_str())
            .collect();
        assert_eq!(playable_ids(&scene, PlayerId::P1), units, "Units alone");
        assert_eq!(playable_ids(&scene, PlayerId::P2).len(), 3, "any card");

        // Flashback spent, with no permission; lent by Sanctum, and spent there too.
        let graveyard = json!([MOONBERRY, STOCKPILE]);
        for (backrow, admitted) in [(json!([]), [1, 0]), (json!([SANCTUM]), [2, 1])] {
            let mut state = scenario(json!({ "p1": { "backrow": backrow, "graveyard": graveyard } }))
                .state()
                .clone();
            assert_eq!(playable_ids(&state, PlayerId::P1).len(), admitted[0]);
            assert_eq!(playable_ids(&state, PlayerId::P2).len(), 0);
            state.players[PlayerId::P1].graveyard[0].flashback_spent = Some(true);
            assert_eq!(playable_ids(&state, PlayerId::P1).len(), admitted[1]);
        }
    }

    /// p1's ready 5/5 against `theirs`, `change` made to it; p1 on turn.
    fn five_five(theirs: Value, change: impl Fn(&mut CardInstance, i32)) -> GameState {
        jackioh_cards::register_all();
        let s = scenario(json!({
            "active": "p1", "turn": 9,
            "p1": { "field": ["stand-in (1) 5/5"] },
            "p2": { "field": theirs, "health": 30 },
        }));
        let id = s.unit_at(PlayerId::P1, 1).id;
        let mut state = s.state().clone();
        let turn = state.turn;
        change(find_instance_mut(&mut state, &id).expect("the 5/5"), turn);
        state
    }

    fn flail(unit: &mut CardInstance) {
        unit.attack_ramp = Some(jackioh_engine::state::AttackRamp {
            attacks: 3,
            percent: 15,
            ends_on_hero: Some(true),
        });
    }

    #[test]
    fn r8389002_a_flail_unit_threatens_one_hit_on_the_hero() {
        let flailed = five_five(json!([]), |unit, _| flail(unit));
        let mut off_turn = flailed.clone();
        off_turn.active = PlayerId::P2;
        let windfury = five_five(json!([]), |unit, _| unit.granted_keywords.push(Keyword::Windfury));
        for w in [&AI_EVAL, &GREEDY_EVAL] {
            assert_eq!(face_threat_with(&flailed, PlayerId::P1, w), 5);
            assert_eq!(face_threat_with(&off_turn, PlayerId::P1, w), 5);
            assert_eq!(face_threat_with(&windfury, PlayerId::P1, w), 10);
        }
    }

    /// The Taunt takes all three swings, so the one that may hit the hero makes the kill.
    #[test]
    fn r8389002_frenzy_gives_a_flail_unit_one_hero_hit_back() {
        let state = five_five(json!(["stand-in (1) 0/15 Taunt"]), |unit, _| {
            flail(unit);
            unit.granted_keywords.push(Keyword::Frenzy);
        });
        assert_eq!(face_threat(&state, PlayerId::P1), 5);
    }

    #[test]
    fn r8389001_the_bar_holds_only_for_this_turns_swings() {
        let state = five_five(json!([]), |unit, turn| {
            unit.memory
                .insert(NO_HERO_ATTACK_TURN_KEY.to_string(), json!(turn));
        });
        let threat = |on_turn_swings| {
            face_threat_from(
                &AuraTable::with_units(&state),
                PlayerId::P1,
                &AI_EVAL,
                on_turn_swings,
            )
        };
        assert_eq!((threat(true), threat(false)), (0, 5));
    }
}
