//! The opponent's reply (SPEC §9.9, https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md "The opponent's reply"). A line that passes
//! the turn is worth what remains after the opponent answers, scored one turn deeper. Rule order:
//! 1. Play handed cards (e.g. bounced units), one drawn guess per secret, judged after the turn's end
//!    while a handed card would be discarded there (R3696001).
//! 2. Face-up activations (up to AI_REPLY.visible_activations), in R4515000's order.
//! 3. Static trades: best value attack (lethal, kill, trade up, face; Deft trials R49).
//! 4. Position switches (R4433000); facing lethal, walls weighed against the best attack (R4187000).
//!
//! Plays and activations take at most AI_REPLY.play_steps of AI_REPLY.max_steps; a turn out of steps ends
//! in up to AI_REPLY.close_steps more (R4810000). Steps are real `reduce` calls (catching unwinds, SURFACE
//! §4.4.9); countdowns left waiting blend in by `AI_REPLY.countdown_share` (R1181000), each at its own wait,
//! the soonest first (R8980000).

use std::cmp::Ordering;
use std::panic::{AssertUnwindSafe, catch_unwind};

use indexmap::{IndexMap, IndexSet};
use jackioh_engine::afflictions::Affliction;
use jackioh_engine::{
    Action, ActionBody, AttackTarget, CardInstance, DelayedAt, GameState, Keyword, KeywordKind, Phase,
    PlayerId, Position, Rng, SECRET_KEY, Selection, active_units_of, burn_on, card_keywords, converts_to,
    effective_life, find_instance, has_countdown, has_keyword, legal_actions, reduce_unpiloted, riders_of,
    secret_of, subsystems, takes_strike_back, temporary_number, toxic_on, unit_view,
};

use crate::candidates::{
    Blow, Exchange, Side, blow, candidate_actions_in, cleaved_neighbours, exchange, front_value, side_of,
    wall_switches,
};
use crate::config::{AI_ACTIVATION_PROBE_ANSWERS, AI_EVAL, AI_GUESS_SEED, AI_REPLY, EvalWeights};
use crate::crits::{StrikeRead, chance_crit_odds, doubled, pending_rider_keywords};
use crate::evaluate::{
    NextSwing, Prices, coming_mana, evaluate_priced, float_credit, heal_converted, heal_worth,
    hero_ticks_added, hero_ticks_added_by, kill_worth, unit_worth,
};
use crate::lethal::{deft_ready_switch, ready_gap};
use crate::simulate::{
    AnswersTried, LineStatus, SimStep, best_auto_answer, charge_announced, line_status, note_sim_panic,
    own_prompt_answered, ranks_every_card, simulate, surcharge_nodes, unspent_price,
};
use crate::types::{NodeCounter, StoppedBy};
use jackioh_engine::combat::sweep_weight;
use jackioh_engine::damage::{ProjectedPools, covered, project_hit, project_strike_uncovered, strike_raise};
use jackioh_engine::damage_rules::near_attack_armor;
use jackioh_engine::items::next_ramp_bonus;
use jackioh_engine::query::cleave_struck_in;
use jackioh_engine::ranks::{FightCall, fight_call};

/// `trade_value`'s answer: the attack's static worth and what it kills.
pub(crate) struct Trade {
    pub(crate) value: f64,
    pub(crate) kills: bool,
    pub(crate) splash_kills: bool,
}

/// §4.4 step 8: a Lifesteal heal of `amount` to `healer`: `heal_worth` on the hero curve, or, when a heal
/// converter turns it to damage (E8, R413), minus that much Pierce damage on its own hero.
fn lifesteal_value(state: &GameState, healer: PlayerId, amount: i32) -> f64 {
    if heal_converted(state, healer) {
        // E8, R413: no Armor pass, as Pierce; `damage.rs` never multiplies a replaced heal.
        -reply_face_value(state, healer, amount)
    } else {
        heal_worth(state, healer, amount, &AI_EVAL)
    }
}

/// One attack on a unit as the static trader reads it (`fight`).
pub(crate) struct Fight {
    pub(crate) a: Side,
    pub(crate) t: Side,
    pub(crate) combat: Exchange,
    /// The attacker's blow on the target.
    pub(crate) out: Blow,
    /// The target's strike back; nothing when none reaches the attacker (R783000).
    pub(crate) back: Blow,
    pub(crate) kills: bool,
    /// Whether the attacker itself falls (or is exiled, R4065001), not the front that takes the strike back
    /// for it (R10343021): that one falls when `back.kills`.
    pub(crate) dies: bool,
    /// R10343021: the front that takes the strike back for a Two-Man rear.
    pub(crate) front: Option<CardInstance>,
    pub(crate) lands: bool,
}

/// §4.3 for `attacker` hitting the Unit `target`, each blow by `blow` (R2179005), First Strike first and
/// no strike back on a Ranged attacker unless the target is Ranged too (R783000).
pub(crate) fn fight(state: &GameState, attacker: &CardInstance, target: &CardInstance) -> Fight {
    fight_as(state, attacker, target, false)
}

/// `side_of` a Unit `attacker`'s own strike or Cleave hits: its Armor with the engine's near-attack Armor
/// (R7772002, R9320000), which a strike back never meets, so only an attack's target and splash read it.
fn attacked_side(state: &GameState, attacker: &CardInstance, struck: &CardInstance) -> Side {
    let mut side = side_of(state, struck);
    side.view.armor += near_attack_armor(state, struck, Some(attacker), true);
    side
}

/// R5237010, R4591004: a tag-immune or Immune Unit takes no hit.
fn unreached(state: &GameState, from: &CardInstance, to: &CardInstance) -> bool {
    jackioh_engine::restrictions::tag_cannot_reach(state, Some(from), to)
        || jackioh_engine::effects::firewall::units_immune_now(state, to)
}

/// `fight`, with `critted` the attacker's strike doubled with Pierce as a crit lands (R5865609), and a
/// pending crit rider's always (R5865608). R9320000: the target's Armor counts its near-attack Armor.
fn fight_as(state: &GameState, attacker: &CardInstance, target: &CardInstance, critted: bool) -> Fight {
    let mut a = side_of(state, attacker);
    let mut t = attacked_side(state, attacker, target);
    // R5865217: an unspent rider's keywords.
    for keyword in pending_rider_keywords(state, attacker) {
        match keyword.kind() {
            KeywordKind::FirstStrike => a.first_strike = true,
            KeywordKind::Pierce => a.pierce = true,
            KeywordKind::Poisonous => a.poisonous = true,
            _ => {}
        }
        if !a.view.keywords.iter().any(|held| held.kind() == keyword.kind()) {
            a.view.keywords.push(keyword);
        }
    }
    let front = jackioh_engine::zones::front_of(state, attacker).cloned();
    // R1120, R1283: the bonus and the lane multiplier included.
    let combat = exchange(state, attacker, &a.view, target, &t.view, critted);
    a.pierce |= combat.strike.main_crits();
    // R8286000: VG #209's fight by rank comes first, and its loser takes no part in the combat.
    if let FightCall::Loser(loser) = fight_call(state, attacker, target) {
        let dies = loser == attacker.id;
        if !(if dies { &a } else { &t }).indestructible {
            a.exiles = false;
            t.exiles = false;
            return Fight {
                a,
                t,
                combat,
                kills: !dies,
                dies,
                front: None,
                out: Blow::default(),
                back: Blow::default(),
                lands: false,
            };
        }
    }
    let mut out = if unreached(state, attacker, target) {
        Blow::default()
    } else {
        blow(&a, combat.hit, combat.poisonous, &t)
    };
    // R10343021: a front that is no Unit takes nothing.
    let mut back = match jackioh_engine::zones::taker_of(state, attacker) {
        Some(taker) if takes_strike_back(state, attacker, target) && !unreached(state, target, taker) => {
            let shield = front.as_ref().map(|front| side_of(state, front));
            blow(&t, combat.strike_back, t.poisonous, shield.as_ref().unwrap_or(&a))
        }
        _ => Blow::default(),
    };
    // §4.3 step 1: a First Strike attacker that destroys its target first takes no strike back.
    if a.first_strike && !t.first_strike && out.kills {
        back = Blow::default();
    }
    // §4.3 step 1, R4171000: an attacker a First Strike defender destroys first strikes nothing at all.
    let lands = !(t.first_strike && !a.first_strike && back.kills && front.is_none());
    if !lands {
        out = Blow::default();
    }
    Fight {
        a,
        t,
        combat,
        kills: out.kills,
        dies: back.kills && front.is_none(),
        front,
        out,
        back,
        lands,
    }
}

/// One Unit a Cleave hits beside the target (`splashes`).
pub(crate) struct Splash {
    pub(crate) unit: CardInstance,
    pub(crate) side: Side,
    pub(crate) blow: Blow,
}

/// §4.4 step 10: what `attacker`'s Cleave does beside `target` in the attack `fought`, read as the strike is
/// (R9320000). R63: it lands whenever the strike does (`lands`). R4064000: each splash spends what the blow
/// left of the pools.
pub(crate) fn splashes(
    state: &GameState,
    attacker: &CardInstance,
    target: &CardInstance,
    fought: &Fight,
) -> Vec<Splash> {
    let Fight { a, t, combat, .. } = fought;
    if !has_keyword(&a.view.keywords, KeywordKind::Cleave) || !fought.lands {
        return Vec::new();
    }
    let mut pool = t.pool - fought.out.soaked;
    cleaved_neighbours(state, attacker, target)
        .into_iter()
        .map(|unit| {
            let mut side = attacked_side(state, attacker, &unit);
            side.pool = pool;
            let blow = if unreached(state, attacker, &unit) {
                Blow::default()
            } else {
                blow(a, combat.splash, combat.poisonous, &side)
            };
            pool -= blow.soaked;
            Splash { unit, side, blow }
        })
        .collect()
}

/// R4064001, R5229000: the worth `unit` loses to `burn` more Burn and `toxic` more Toxic (R3822000).
fn counters_price(state: &GameState, unit: &CardInstance, burn: i32, toxic: i32, prices: &Prices) -> f64 {
    if burn <= 0 && toxic <= 0 {
        return 0.0;
    }
    let mut afflicted = unit.clone();
    if burn > 0 {
        afflicted.counters.burn = Some(burn_on(unit).saturating_add(burn));
    }
    if toxic > 0 {
        afflicted.counters.toxic = Some(toxic_on(unit).saturating_add(toxic));
    }
    (unit_worth(state, unit, &AI_EVAL, prices) - unit_worth(state, &afflicted, &AI_EVAL, prices)).max(0.0)
}

/// R4064001: `counters_price` of `amount` more of `kind`, a converting hit's worth to its striker.
fn counter_price(
    state: &GameState,
    unit: &CardInstance,
    kind: Affliction,
    amount: i32,
    prices: &Prices,
) -> f64 {
    match kind {
        Affliction::Burn => counters_price(state, unit, amount, 0, prices),
        Affliction::Toxic => counters_price(state, unit, 0, amount, prices),
    }
}

/// R5229000, §4.4 step 7: `counters_price` of a blow's riders on `unit` as the blow leaves it, so a Burn
/// finishing the hit's work reads as the kill it becomes at the turn's end.
fn riders_price(
    state: &GameState,
    unit: &CardInstance,
    dealt: i32,
    burn: i32,
    toxic: i32,
    prices: &Prices,
) -> f64 {
    if burn <= 0 && toxic <= 0 {
        return 0.0;
    }
    let mut struck = unit.clone();
    struck.damage = struck.damage.saturating_add(dealt.max(0));
    counters_price(state, &struck, burn, toxic, prices)
}

/// The opponent's static value of `attacker` hitting `target` (§4.3, by `fight`, R783000): the kill's
/// `kill_worth` (`unit_worth` if exiled, R4065001) less the attacker's if it dies too, else a little per
/// point dealt so a second attacker can finish it; only its loss when struck first (R4171000). Plus
/// `AI_REPLY.cleave_share` of what a Cleave splash kills or unshields (R63, R3546001, R4257000), a Trample
/// excess as a face hit and a Lifesteal heal. With `AI_EVAL.pool_and_conversion_read`, a converting blow is
/// worth its counter (R4064001) and pools soak blow, then splashes (R4064000); with `damage_rider_read` too,
/// riders count (§4.4 step 7, R5229000). The move order reads `kills` and `splash_kills`.
pub(crate) fn trade_value(
    state: &GameState,
    attacker: &CardInstance,
    target_id: &str,
    prices: &Prices,
) -> Trade {
    let (plain, wins) = trade_value_as(state, attacker, target_id, prices, false);
    // R5865609: a chance crit's attack is worth the mean of its two outcomes; what it kills is the plain one's.
    // R9321000: an excess lethal without the crit is the win, no mean of it.
    let odds = chance_crit_odds(state, attacker);
    if odds <= 0.0 || wins || !plain.value.is_finite() {
        return plain;
    }
    let (critted, _) = trade_value_as(state, attacker, target_id, prices, true);
    Trade {
        value: (1.0 - odds) * plain.value + odds * critted.value,
        ..plain
    }
}

/// `trade_value` in one outcome, a chance crit landing when `critted`, and whether its Trample excess alone
/// is lethal to the hero.
fn trade_value_as(
    state: &GameState,
    attacker: &CardInstance,
    target_id: &str,
    prices: &Prices,
    critted: bool,
) -> (Trade, bool) {
    let Some(target) = find_instance(state, target_id) else {
        let none = Trade {
            value: f64::NEG_INFINITY,
            kills: false,
            splash_kills: false,
        };
        return (none, false);
    };
    let fought = fight_as(state, attacker, target, critted);
    let cleaved = splashes(state, attacker, target, &fought);
    let Fight {
        a,
        t,
        combat,
        out,
        back,
        kills,
        dies,
        front,
        lands,
    } = fought;
    let struck = front.as_ref().unwrap_or(attacker);
    // §4.4 step 5: a Trample hit counts on a unit only up to its health; the rest is step 9's on the hero.
    let trample = has_keyword(&a.view.keywords, KeywordKind::Trample);
    let on_unit = |dealt: i32, to: &Side| {
        if trample {
            dealt.min(to.view.health.max(0))
        } else {
            dealt
        }
    };

    let mut cleave_value = 0.0;
    let mut splashed = 0;
    let mut splash_kills = false;
    for Splash {
        unit: neighbour,
        side: n,
        blow: splash,
    } in &cleaved
    {
        splashed += on_unit(splash.dealt, n);
        if splash.kills {
            splash_kills = true;
            cleave_value += AI_REPLY.cleave_share * unit_worth(state, neighbour, &AI_EVAL, prices);
        } else if splash.pops_shield {
            cleave_value += AI_REPLY.cleave_share * AI_EVAL.keyword.divine_shield;
        } else if let Some(kind) = a.converts {
            cleave_value +=
                AI_REPLY.cleave_share * counter_price(state, neighbour, kind, splash.converted, prices);
        } else {
            // R5229000: riders on a neighbour left standing.
            cleave_value += AI_REPLY.cleave_share
                * riders_price(
                    state,
                    neighbour,
                    splash.dealt,
                    splash.rider_burn,
                    splash.rider_toxic,
                    prices,
                );
        }
    }

    // R1124, R4065001: an exiling blow removes the whole unit (`unit_worth`: no Death, no Reborn body).
    let removed = |side: &Side, unit: &CardInstance| {
        if side.exiles {
            unit_worth(state, unit, &AI_EVAL, prices)
        } else {
            kill_worth(state, unit, &AI_EVAL, prices)
        }
    };
    let mut value = if kills {
        removed(&a, target)
    } else {
        AI_REPLY.chip_per_damage * f64::from(out.dealt.min(t.view.health))
    };
    if out.pops_shield {
        value += AI_EVAL.keyword.divine_shield;
    }
    // R4064001: converting blows are worth their counters, the strike back's costing the attacker.
    if lands && let Some(kind) = a.converts {
        value += counter_price(state, target, kind, out.converted, prices);
    }
    // R5229000, §4.4 step 7 (`fight` empties a blow that never lands).
    value += riders_price(state, target, out.dealt, out.rider_burn, out.rider_toxic, prices);
    if dies || back.kills {
        value -= removed(&t, struck);
    }
    if let Some(kind) = t.converts
        && !(a.first_strike && !t.first_strike && kills)
    {
        value -= counter_price(state, struck, kind, back.converted, prices);
    }
    value -= riders_price(
        state,
        struck,
        back.dealt,
        back.rider_burn,
        back.rider_toxic,
        prices,
    );
    // §4.4 step 9: the excess goes on to the hero through Armor and caps (a Cleave's too, R176).
    let trampled = if !trample || !lands {
        0
    } else if combat.strike.is_plain(state, attacker) {
        subsystems::projected_damage(
            state,
            attacker,
            &AttackTarget::Unit {
                instance: target.clone(),
            },
        )
    } else {
        // R9321000: as the crit or the rider leaves it.
        trampled_excess(state, attacker, target, &a.view.keywords, &combat)
    };
    if trampled > 0 {
        value += outcome_face_value(state, target.controller, trampled, critted);
    }
    // §4.4 step 8: Lifesteal heals all each hit deals, a Trample hit's rest as it lands on the hero.
    if lands && has_keyword(&a.view.keywords, KeywordKind::Lifesteal) {
        let amount = on_unit(out.dealt, &t) + splashed + trampled;
        value += lifesteal_value(state, attacker.controller, amount);
    }
    let trade = Trade {
        value: value + cleave_value,
        kills,
        splash_kills,
    };
    (
        trade,
        trampled > 0 && is_lethal_to(state, target.controller, trampled),
    )
}

/// R9321000: `attacker` as the source of a hit that has Pierce by `crits` or its layered `keywords` (a
/// pending rider's included), which the engine's projection reads off the source.
fn striking(attacker: &CardInstance, keywords: &[Keyword], crits: bool) -> CardInstance {
    let mut source = attacker.clone();
    if crits || has_keyword(keywords, KeywordKind::Pierce) {
        source.granted_keywords.push(Keyword::Pierce);
    }
    source
}

/// §4.4 steps 5 and 9, for a Trample `source`: what a hit of `amount` deals `unit`, and its excess as it
/// lands on `unit`'s hero, never doubled again (R5865000).
fn hit_and_excess(
    state: &GameState,
    source: &CardInstance,
    unit: &CardInstance,
    amount: i32,
    pools: &mut ProjectedPools,
) -> (i32, i32) {
    let on_unit = AttackTarget::Unit {
        instance: unit.clone(),
    };
    let after = project_strike_uncovered(state, source, &on_unit, amount, pools);
    let health = unit_view(state, unit).health.max(0);
    if after <= health {
        return (covered(state, &on_unit, after), 0);
    }
    let on_hero = AttackTarget::Hero {
        player: unit.controller,
    };
    let onto_hero = project_hit(state, Some(source), &on_hero, after - health, pools);
    (covered(state, &on_unit, health), onto_hero)
}

/// R9321000: the excess a Trample strike that crits or rides sends the hero, hit by hit in the engine's order
/// (`subsystems::projected_damage`'s, which reads neither): the blow, the Cleave splashes, then a sweep.
fn trampled_excess(
    state: &GameState,
    attacker: &CardInstance,
    target: &CardInstance,
    keywords: &[Keyword],
    combat: &Exchange,
) -> i32 {
    let strike = &combat.strike;
    let main = striking(attacker, keywords, strike.main_crits());
    let other = striking(attacker, keywords, strike.other_crits());
    let mut pools = ProjectedPools::default();
    let mut earlier: Vec<(String, i32)> = Vec::new();
    let mut total = 0;
    for unit in cleave_struck_in(state, keywords, target) {
        // R9320000: `combat`'s amounts already count the raise.
        let (source, amount) = if unit.id == target.id {
            (&main, combat.hit)
        } else {
            (&other, combat.splash)
        };
        let (dealt, onto_hero) = hit_and_excess(state, source, &unit, amount, &mut pools);
        total += onto_hero;
        earlier.push((unit.id, dealt));
    }
    let swept = Sweep {
        source: &other,
        amount: combat.swept,
        crits: strike.other_crits(),
        struck: Some(target),
        earlier: &earlier,
    };
    total + swept.excess(state, &mut pools)
}

/// R3554008, R4221003: a Trample sweeper's hits on the enemy Units its attack did not strike.
struct Sweep<'a> {
    source: &'a CardInstance,
    /// One weight's hit, its crit counted and its raise not.
    amount: i32,
    crits: bool,
    struck: Option<&'a CardInstance>,
    /// What the attack dealt each Unit before the sweep (R4290001).
    earlier: &'a [(String, i32)],
}

impl Sweep<'_> {
    /// What they send the hero.
    fn excess(&self, state: &GameState, pools: &mut ProjectedPools) -> i32 {
        let mut total = 0;
        for unit in active_units_of(state, self.source.controller.opponent()) {
            if self.struck.is_some_and(|struck| struck.id == unit.id) {
                continue;
            }
            let Some(weight) = sweep_weight(state, self.source, unit) else {
                continue;
            };
            let mut now = unit.clone();
            if let Some((_, dealt)) = self.earlier.iter().find(|(id, _)| *id == unit.id) {
                if self.amount > 0 && has_keyword(&unit_view(state, unit).keywords, KeywordKind::DivineShield)
                {
                    now.divine_shield_spent = Some(true);
                }
                now.damage += dealt;
            }
            let amount = self.amount * weight;
            let amount = amount + doubled(strike_raise(state, self.source, amount), self.crits);
            total += hit_and_excess(state, self.source, &now, amount, pools).1;
        }
        total
    }
}

/// Whether `damage` ends `seat`: at its `effective_life` or past it, unless it cannot lose (R2201000).
fn is_lethal_to(state: &GameState, seat: PlayerId, damage: i32) -> bool {
    jackioh_engine::can_lose(state, seat) && damage >= effective_life(state, seat)
}

/// Static trader's value of `damage` to `seat`'s hero: `AI_EVAL.win` if lethal against `effective_life`
/// (pool in Duos, R964000; never if cannot lose, R2201000), else `AI_REPLY.face_per_damage` per point.
pub fn reply_face_value(state: &GameState, seat: PlayerId, damage: i32) -> f64 {
    outcome_face_value(state, seat, damage, false)
}

/// `reply_face_value`, a hit only a chance crit makes lethal (`critted`) at its points, never the win: no
/// plan leans on a roll (R5865500, R9321000).
fn outcome_face_value(state: &GameState, seat: PlayerId, damage: i32, critted: bool) -> f64 {
    if !critted && is_lethal_to(state, seat, damage) {
        AI_EVAL.win
    } else {
        AI_REPLY.face_per_damage * f64::from(damage)
    }
}

/// R5310000, §4.4 step 2: `w.hero_armor` at `AI_REPLY.face_per_damage` per point of `defender`'s hero's
/// Armor a hit of `attack` wears (R5183000), even one it takes whole. 0 without `w.armor_wear_read`, for
/// Pierce (R346), on an aura's or modifier's Armor, or on a hero immune to damage.
pub(crate) fn armor_wear_value(
    state: &GameState,
    defender: PlayerId,
    attack: i32,
    pierce: bool,
    w: &EvalWeights,
) -> f64 {
    if !w.armor_wear_read {
        return 0.0;
    }
    let mut worn = 0;
    subsystems::projected_hero_damage_worn(state, defender, attack, pierce, &mut worn);
    AI_REPLY.face_per_damage * w.hero_armor * f64::from(worn)
}

/// The static trader's value of `attacker` hitting `defender`'s hero, for the reply and the move order:
/// `AI_EVAL.win` if `face_is_lethal`, else `reply_face_value` of the damage through Armor, caps and pools
/// (R4064000), or a converting hit's counter ticks (R4064001), both by `AI_EVAL.pool_and_conversion_read`.
/// A hit leaving the hero life adds its riders' ticks (with `damage_rider_read` too, §4.4 step 7,
/// R5229000), its Armor's wear (R5310000) and a Lifesteal heal. R9321000: a sure crit and a pending rider
/// count as on a Unit (`StrikeRead`), and a chance crit is worth the mean of its two outcomes, each through
/// the hero's Armor, caps and pools, unless the plain one is already the win.
pub(crate) fn face_value(
    state: &GameState,
    attacker: &CardInstance,
    defender: PlayerId,
    face_is_lethal: bool,
) -> f64 {
    if face_is_lethal {
        return AI_EVAL.win;
    }
    let plain = face_value_as(state, attacker, defender, false);
    let odds = chance_crit_odds(state, attacker);
    if odds <= 0.0 || plain >= AI_EVAL.win {
        return plain;
    }
    (1.0 - odds) * plain + odds * face_value_as(state, attacker, defender, true)
}

/// A strike on a hero as `face_value` reads it.
struct HeroHit {
    /// The hit before §4.4 step 2, its rider and crit counted.
    struck: i32,
    pierce: bool,
    /// What reaches the hero, a sweep's Trample excess included.
    damage: i32,
    lifesteal: bool,
}

fn hero_hit(state: &GameState, attacker: &CardInstance, defender: PlayerId, critted: bool) -> HeroHit {
    let mut view = unit_view(state, attacker);
    let read = AI_EVAL.pool_and_conversion_read;
    let on_hero = AttackTarget::Hero { player: defender };
    let strike = StrikeRead::of(state, attacker, &view.keywords, critted);
    if strike.is_plain(state, attacker) {
        let pierce = has_keyword(&view.keywords, KeywordKind::Pierce);
        return HeroHit {
            struck: view.attack,
            pierce,
            // R4064000: what the hero's side's pools have left (R4032000).
            damage: if read {
                subsystems::projected_damage(state, attacker, &on_hero)
            } else {
                subsystems::projected_hero_damage(state, defender, view.attack, pierce)
            },
            lifesteal: has_keyword(&view.keywords, KeywordKind::Lifesteal),
        };
    }
    // R9321000: the engine's order, `combat::strike`'s then `deal_damage`'s: Attack, ramp, rider, raise, crit.
    view.keywords.extend(pending_rider_keywords(state, attacker));
    let attack = view.attack + next_ramp_bonus(state, attacker);
    let main = strike.main(attack);
    let struck = main + doubled(strike_raise(state, attacker, main), strike.main_crits());
    let source = striking(attacker, &view.keywords, strike.main_crits());
    let pierce = strike.main_crits() || has_keyword(&view.keywords, KeywordKind::Pierce);
    let damage = if read {
        let mut pools = ProjectedPools::default();
        let blow = project_hit(state, Some(&source), &on_hero, struck, &mut pools);
        let swept = if has_keyword(&view.keywords, KeywordKind::Trample) {
            let other = striking(attacker, &view.keywords, strike.other_crits());
            let sweep = Sweep {
                source: &other,
                amount: strike.other(attack),
                crits: strike.other_crits(),
                struck: None,
                earlier: &[],
            };
            sweep.excess(state, &mut pools)
        } else {
            0
        };
        blow + swept
    } else {
        subsystems::projected_hero_damage(state, defender, struck, pierce)
    };
    HeroHit {
        struck,
        pierce,
        damage,
        lifesteal: has_keyword(&view.keywords, KeywordKind::Lifesteal),
    }
}

/// `face_value` in one outcome, a chance crit landing when `critted`.
fn face_value_as(state: &GameState, attacker: &CardInstance, defender: PlayerId, critted: bool) -> f64 {
    let read = AI_EVAL.pool_and_conversion_read;
    let HeroHit {
        struck,
        pierce,
        damage,
        lifesteal,
    } = hero_hit(state, attacker, defender, critted);
    // R4064001: no damage; worth the life its counter's ticks add.
    if read && let Some(kind) = converts_to(state, attacker) {
        let converted = subsystems::projected_hero_damage(state, defender, struck, pierce);
        return AI_REPLY.face_per_damage
            * AI_EVAL.hero_affliction
            * f64::from(hero_ticks_added(state, defender, kind, converted, &AI_EVAL));
    }
    let mut hit = outcome_face_value(state, defender, damage, critted);
    // A lethal hit is the win, whatever it heals or adds.
    if hit >= AI_EVAL.win {
        return hit;
    }
    // R5310000, §4.4 step 2: even a hit the Armor takes whole wears it (R5183000).
    hit += armor_wear_value(state, defender, struck, pierce, &AI_EVAL);
    // R5229000, §4.4 step 7: riders priced as a counter's ticks.
    if read && AI_EVAL.damage_rider_read && damage < effective_life(state, defender) {
        let (burn, toxic) = riders_of(state, attacker).after(damage);
        if burn > 0 || toxic > 0 {
            hit += AI_REPLY.face_per_damage
                * AI_EVAL.hero_affliction
                * f64::from(hero_ticks_added_by(state, defender, burn, toxic, &AI_EVAL));
        }
    }
    // §4.4 step 8: Lifesteal heals what the hit deals.
    if !lifesteal {
        return hit;
    }
    hit + lifesteal_value(state, attacker.controller, damage)
}

/// Ranked attacks worth making from `legal`; with `face_is_lethal` each hero attack is `AI_EVAL.win`.
fn ranked_attacks(
    state: &GameState,
    seat: PlayerId,
    legal: &[ActionBody],
    face_is_lethal: bool,
    prices: &Prices,
) -> Vec<ActionBody> {
    // By the attacker's own read (`front_value`), hits worth nothing left out.
    let attacker_side = seat.opponent();
    let mut ranked: Vec<(ActionBody, f64)> = legal
        .iter()
        .map(|action| {
            (
                action.clone(),
                front_value(state, attacker_side, action, face_is_lethal, prices),
            )
        })
        .filter(|(_, value)| *value > 0.0)
        .collect();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal));
    ranked.into_iter().map(|(action, _)| action).collect()
}

/// One opponent action reduced with its surcharges: `None` if the counter cannot pay them
/// (R4809000), else the state reached, or the refusal or caught panic as `Err`.
fn reduce_for(
    state: &GameState,
    actor: PlayerId,
    action: &ActionBody,
    counter: &dyn NodeCounter,
) -> Option<SimStep> {
    // R4809000: cut here, not node by node, nor read as passed up.
    let surcharge = surcharge_nodes(state, actor, action);
    if counter.used() + surcharge > counter.limit() {
        return None;
    }
    for _ in 0..surcharge {
        if !counter.take() {
            return None;
        }
    }
    let action = Action::new(action.clone(), actor, format!("reply:{}", counter.used()));
    match catch_unwind(AssertUnwindSafe(|| reduce_unpiloted(state, &action))) {
        Ok(next) if next.error.is_none() => {
            charge_announced(counter, state, &action.body, &next);
            let mut after = next.state;
            crate::jlards::settle_deal(&mut after, &next.events, actor);
            Some(Ok(after))
        }
        Ok(next) => Some(Err(next.error.unwrap_or_default())),
        Err(payload) => Some(Err(note_sim_panic(counter, payload.as_ref()))),
    }
}

/// `known_play`'s, `visible_activation`'s, `deft_switch`'s and `defense_switch`'s answer.
pub(crate) enum Known {
    /// The counter refused a node.
    Cut,
    /// No such play is worth making.
    Nothing,
    Played(Box<GameState>),
}

/// R3696001: whether `opp` holds a hand card the seat can see (not in `hidden`) that this turn's
/// cleanup discards: Temporary with a count of 1 left (R637, R2179001).
fn doomed_known_card(state: &GameState, opp: PlayerId, hidden: &IndexSet<String>) -> bool {
    state.players[opp].hand.iter().any(|card| {
        !hidden.contains(&card.id)
            && temporary_number(&card_keywords(state, card)).is_some_and(|left| left <= 1)
    })
}

/// R3696001: whether playing `instance_id` guesses an unrevealed secret `seat` owns, named by the card's
/// link (R862, R860).
fn guesses_secret(state: &GameState, seat: PlayerId, instance_id: &str) -> bool {
    find_instance(state, instance_id)
        .and_then(|card| card.memory.get(SECRET_KEY))
        .and_then(|link| link.as_str())
        .and_then(|id| secret_of(state, id))
        .is_some_and(|secret| secret.owner == seat && secret.revealed != Some(true))
}

/// R3696001: `plays` with each `guesses_secret` card's plays cut to one, in the first one's place,
/// drawn on `AI_GUESS_SEED`'s stream before any evaluation, so it never reads the secret (R185, R860).
fn one_guess_per_card(state: &GameState, seat: PlayerId, plays: Vec<ActionBody>) -> Vec<ActionBody> {
    let guessed = |play: &ActionBody| match play {
        ActionBody::Play { instance_id, .. } if guesses_secret(state, seat, instance_id) => {
            Some(instance_id.clone())
        }
        _ => None,
    };
    let mut settled: IndexSet<String> = IndexSet::new();
    let mut out: Vec<ActionBody> = Vec::with_capacity(plays.len());
    for play in &plays {
        let Some(card) = guessed(play) else {
            out.push(play.clone());
            continue;
        };
        if !settled.insert(card.clone()) {
            continue;
        }
        let guesses: Vec<&ActionBody> = plays
            .iter()
            .filter(|other| guessed(other).as_deref() == Some(card.as_str()))
            .collect();
        let stream = format!("{AI_GUESS_SEED}:{}:{card}", state.seed);
        let picked = Rng::new(&stream, 0).pick(&guesses).copied().unwrap_or(play);
        out.push(picked.clone());
    }
    out
}

/// Step 1: the best play of a known hand card (not in `hidden`) that beats standing still. R3696001: one
/// guess per secret-guessing card, all judged after `opp`'s turn end while a known card would be discarded.
/// R5679002: a play that ranks every shipped card (`ranks_every_card`) is held back as a hidden card's is.
fn known_play(
    state: &GameState,
    seat: PlayerId,
    legal: &[ActionBody],
    hidden: &IndexSet<String>,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Known {
    let opp = seat.opponent();
    let plays: Vec<ActionBody> = candidate_actions_in(state, opp, legal.to_vec(), prices)
        .into_iter()
        .filter(|action| {
            matches!(action, ActionBody::Play { instance_id, .. } if !hidden.contains(instance_id))
                && !ranks_every_card(state, action)
        })
        .collect();
    let plays: Vec<ActionBody> = one_guess_per_card(state, seat, plays)
        .into_iter()
        .take(AI_REPLY.known_plays.max(0) as usize)
        .collect();
    best_try(
        state,
        opp,
        &plays,
        doomed_known_card(state, opp, hidden),
        counter,
        prices,
    )
}

/// `opp`'s evaluation of `state`, with `at_close` after it ends its turn there (R3696001; `state`'s if the
/// end is refused). `None` when the counter refused a node.
fn judged(
    state: &GameState,
    opp: PlayerId,
    at_close: bool,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Option<f64> {
    let closed = if at_close {
        simulate(state, opp, &ActionBody::EndTurn, counter, prices)?.ok()
    } else {
        None
    };
    Some(evaluate_priced(
        closed.as_ref().unwrap_or(state),
        opp,
        NextSwing::Enemy,
        &AI_EVAL,
        prices,
    ))
}

/// The best of `tries` by `opp`'s evaluation: a win at once, else the one beating standing still most
/// (ties: list order), judged after the turn end with `at_close` (R3696001). `Known::Cut` when the counter
/// refused a node or a try's surcharge does not fit it (R4809000).
fn best_try(
    state: &GameState,
    opp: PlayerId,
    tries: &[ActionBody],
    at_close: bool,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Known {
    best_try_answering(state, opp, tries, at_close, false, counter, prices)
}

/// `best_try`, and with `answer_own` (R5678000) a try that leaves `opp`'s own prompt open is judged at its best
/// answers (`best_auto_answer`, one node an answer), up to `AI_ACTIVATION_PROBE_ANSWERS` prompts one after another.
fn best_try_answering(
    state: &GameState,
    opp: PlayerId,
    tries: &[ActionBody],
    at_close: bool,
    answer_own: bool,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Known {
    if tries.is_empty() {
        return Known::Nothing;
    }
    let mut best: Option<GameState> = None;
    let Some(mut best_value) = judged(state, opp, at_close, counter, prices) else {
        return Known::Cut;
    };
    for action in tries {
        // R4809000: past `simulate`'s node, cut rather than read as held back.
        let surcharge = surcharge_nodes(state, opp, action);
        if surcharge > 0 && counter.used() + 1 + surcharge > counter.limit() {
            return Known::Cut;
        }
        let mut step = simulate(state, opp, action, counter, prices);
        for _ in 0..if answer_own {
            AI_ACTIVATION_PROBE_ANSWERS
        } else {
            0
        } {
            let Some(Ok(open)) = &step else { break };
            let asked = open.pending.as_ref().map(|pending| pending.player_id);
            if asked != Some(opp) {
                break;
            }
            step = best_auto_answer(open, opp, AnswersTried::Drawn, counter, "probe", prices);
        }
        let next = match step {
            None => return Known::Cut,
            Some(Err(_)) => continue,
            Some(Ok(next)) => next,
        };
        if next
            .result
            .is_some_and(|result| result.winner.player() == Some(opp))
        {
            return Known::Played(Box::new(next));
        }
        let Some(value) = judged(&next, opp, at_close, counter, prices) else {
            return Known::Cut;
        };
        // Strictly greater, so ties keep move order.
        if value > best_value {
            best_value = value;
            best = Some(next);
        }
    }
    match best {
        Some(state) => Known::Played(Box::new(state)),
        None => Known::Nothing,
    }
}

/// Where a visible activation aims, in try order.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Aim {
    /// At the seat's hero, where a lethal one is.
    SeatHero,
    /// At a card of the seat's: activated removal.
    SeatCard,
    /// Anything else, untargeted ones included.
    Other,
}

fn targets_of(action: &ActionBody) -> &[Selection] {
    match action {
        ActionBody::Activate { targets, .. } | ActionBody::ActivatePower { targets, .. } => {
            targets.as_deref().unwrap_or(&[])
        }
        _ => &[],
    }
}

fn aim_of(state: &GameState, seat: PlayerId, action: &ActionBody) -> Aim {
    let targets = targets_of(action);
    if targets
        .iter()
        .any(|target| matches!(target, Selection::Hero { player } if *player == seat))
    {
        return Aim::SeatHero;
    }
    let at_seat_card = targets.iter().any(|target| {
        matches!(target, Selection::Instance { instance_id }
            if find_instance(state, instance_id).is_some_and(|card| card.controller == seat))
    });
    if at_seat_card { Aim::SeatCard } else { Aim::Other }
}

/// Whether the seat can see the source of `action` (R752): face-up on the field,
/// not a face-down Reveal (R783006) or determinized unseen card.
fn visible_source(state: &GameState, hidden: &IndexSet<String>, action: &ActionBody) -> bool {
    let (ActionBody::Activate { instance_id, .. } | ActionBody::ActivatePower { instance_id, .. }) = action
    else {
        return false;
    };
    !hidden.contains(instance_id)
        && find_instance(state, instance_id).is_some_and(|card| subsystems::is_acting_on_field(state, card))
}

/// R4515000: `action`'s pick (source, ability, modes, targets), less the Tribute set paying for it.
fn pick_of(action: &ActionBody) -> ActionBody {
    let mut pick = action.clone();
    if let ActionBody::Activate { tributes, .. } = &mut pick {
        *tributes = None;
    }
    pick
}

/// R4515000: a card's id and the ability of it a try uses (`None` for a Heroic Power's).
type Source = (String, Option<String>);

/// R4515000: the card and ability `action` uses.
fn source_of(action: &ActionBody) -> Source {
    match action {
        ActionBody::Activate {
            instance_id, ability, ..
        } => (instance_id.clone(), ability.clone()),
        ActionBody::ActivatePower { instance_id, .. } => (instance_id.clone(), None),
        _ => (String::new(), None),
    }
}

/// R4515000: the highest `unit_worth` in `worths` (the seat's Units') among `action`'s targets, else
/// `f64::NEG_INFINITY` (another card of the seat's), ranking it last.
fn aimed_worth(worths: &[(&str, f64)], action: &ActionBody) -> f64 {
    targets_of(action)
        .iter()
        .filter_map(|target| match target {
            Selection::Instance { instance_id } => worths
                .iter()
                .find(|(id, _)| *id == instance_id.as_str())
                .map(|(_, worth)| *worth),
            _ => None,
        })
        .fold(f64::NEG_INFINITY, f64::max)
}

/// The order a reply step tries the visible activations before the cut (`legal_actions`' own order, the
/// activator's targets first and each source lane by lane, would cut the seat's hero, its fifth lane and a
/// second source or ability). R4515000, each group in legal order:
/// 1. every try at the seat's hero, each Tribute set included;
/// 2. at a card of the seat's, one per pick (`pick_of`), round-robin over each source and ability
///    (`source_of`), targets by `aimed_worth`, highest first (its other cards after its Units);
/// 3. the later Tribute sets of those picks;
/// 4. every other try.
///
/// It reads only the tries' targets and the seat's own Units (R185).
fn ordered_tries(
    state: &GameState,
    seat: PlayerId,
    tries: Vec<ActionBody>,
    prices: &Prices,
) -> Vec<ActionBody> {
    // Built lazily, so a step aiming at no card of the seat's reads no unit.
    let mut worths: Option<Vec<(&str, f64)>> = None;
    let mut ordered: Vec<ActionBody> = Vec::with_capacity(tries.len());
    let mut groups: IndexMap<Source, Vec<(f64, ActionBody)>> = IndexMap::new();
    let mut picked: IndexSet<ActionBody> = IndexSet::new();
    let mut waiting: Vec<ActionBody> = Vec::new();
    let mut rest: Vec<ActionBody> = Vec::new();
    for action in tries {
        match aim_of(state, seat, &action) {
            Aim::SeatHero => ordered.push(action),
            Aim::Other => rest.push(action),
            // A pick already dealt, paid by an earlier Tribute set, waits; a new one is noted here.
            Aim::SeatCard if !picked.insert(pick_of(&action)) => waiting.push(action),
            Aim::SeatCard => {
                let table = worths.get_or_insert_with(|| {
                    active_units_of(state, seat)
                        .into_iter()
                        .map(|unit| (unit.id.as_str(), unit_worth(state, unit, &AI_EVAL, prices)))
                        .collect()
                });
                let worth = aimed_worth(table, &action);
                groups
                    .entry(source_of(&action))
                    .or_default()
                    .push((worth, action));
            }
        }
    }
    for picks in groups.values_mut() {
        // Highest first; stable, so equal worths keep legal order.
        picks.sort_by(|a, b| b.0.total_cmp(&a.0));
    }
    let deepest = groups.values().map(Vec::len).max().unwrap_or(0);
    for round in 0..deepest {
        ordered.extend(
            groups
                .values()
                .filter_map(|picks| picks.get(round))
                .map(|(_, pick)| pick.clone()),
        );
    }
    ordered.extend(waiting);
    ordered.extend(rest);
    ordered
}

/// Step 2's tries: `legal`'s visibly sourced activations in `ordered_tries`' order, cut to
/// AI_REPLY.visible_activations.
fn visible_tries(
    state: &GameState,
    seat: PlayerId,
    legal: &[ActionBody],
    hidden: &IndexSet<String>,
    prices: &Prices,
) -> Vec<ActionBody> {
    let tries: Vec<ActionBody> = legal
        .iter()
        .filter(|action| visible_source(state, hidden, action))
        .cloned()
        .collect();
    let mut tries = ordered_tries(state, seat, tries, prices);
    tries.truncate(AI_REPLY.visible_activations.max(0) as usize);
    tries
}

/// Step 2: the best of `visible_tries` by the opponent's own evaluation, when it beats standing still
/// (R4515000's order). R2564000: the root's activation probes try each card's uses through it too.
pub(crate) fn visible_activation(
    state: &GameState,
    seat: PlayerId,
    legal: &[ActionBody],
    hidden: &IndexSet<String>,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Known {
    let tries = visible_tries(state, seat, legal, hidden, prices);
    best_try(state, seat.opponent(), &tries, false, counter, prices)
}

/// R5678000: `visible_activation` for `evaluate::price_uses`, a use's Discover judged at its best answer.
pub(crate) fn answered_activation(
    state: &GameState,
    seat: PlayerId,
    legal: &[ActionBody],
    hidden: &IndexSet<String>,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Known {
    let tries = visible_tries(state, seat, legal, hidden, prices);
    best_try_answering(state, seat.opponent(), &tries, false, true, counter, prices)
}

/// Step 3, R49: Deft units in Defense may switch to Attack and still attack. Each whose switch `legal` lists
/// and whose attack is unspent is tried in order, one node; the first whose own attack then ranks best
/// keeps the switch.
fn deft_switch(
    state: &GameState,
    seat: PlayerId,
    legal: &[ActionBody],
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Known {
    let opp = seat.opponent();
    for action in legal {
        let ActionBody::SwitchPosition { instance_id } = action else {
            continue;
        };
        if !deft_ready_switch(state, instance_id) {
            continue;
        }
        if !counter.take() {
            return Known::Cut;
        }
        let Some(stepped) = reduce_for(state, opp, action, counter) else {
            return Known::Cut;
        };
        let Ok(switched) = stepped else {
            continue;
        };
        let after = legal_actions(&switched, opp);
        // One hit at a time (`face_is_lethal` off).
        let best = ranked_attacks(&switched, seat, &after, false, prices)
            .into_iter()
            .next();
        if matches!(&best, Some(ActionBody::Attack { attacker_id, .. }) if attacker_id == instance_id) {
            return Known::Played(Box::new(switched));
        }
    }
    Known::Nothing
}

/// Step 4: with no attack worth making, the best of `defense_switch_tries`, one node each, if it
/// beats standing still: to Defense (§4.1, R49), or back to Attack without Deft (R4433000), which spends
/// the unit's exertion, so it attacks from its next turn.
fn defense_switch(
    state: &GameState,
    seat: PlayerId,
    legal: &[ActionBody],
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Known {
    let tries = defense_switch_tries(
        state,
        legal,
        AI_REPLY.defense_switches.max(0) as usize,
        AI_REPLY.attack_switches.max(0) as usize,
    );
    best_try(state, seat.opponent(), &tries, false, counter, prices)
}

/// Step 4's tries, in `legal` order: switches to Defense of units in Attack, up to `defense_cap`, then back
/// to Attack of units in Defense without Deft, up to `attack_cap` (R4433000); a Deft one is step 3's
/// (`deft_switch`, R49). `legal` lists no spent switch (§4.1), so none flips twice.
fn defense_switch_tries(
    state: &GameState,
    legal: &[ActionBody],
    defense_cap: usize,
    attack_cap: usize,
) -> Vec<ActionBody> {
    let mut to_defense = Vec::new();
    let mut to_attack = Vec::new();
    for action in legal {
        let ActionBody::SwitchPosition { instance_id } = action else {
            continue;
        };
        let Some(unit) = find_instance(state, instance_id) else {
            continue;
        };
        let view = unit_view(state, unit);
        match view.position {
            Position::Atk if to_defense.len() < defense_cap => to_defense.push(action.clone()),
            Position::Def
                if to_attack.len() < attack_cap && !has_keyword(&view.keywords, KeywordKind::Deft) =>
            {
                to_attack.push(action.clone());
            }
            _ => {}
        }
    }
    to_defense.extend(to_attack);
    to_defense
}

/// Step 4, R4187000: facing lethal, the best of `attack` and up to `AI_REPLY.defense_switches` walls
/// (`wall_switches`, R2976000), one node each. None while the attacks left reach the seat's face together
/// (`ready_gap`), nor for a Deft unit that may still attack (R49).
fn lethal_wall(
    state: &GameState,
    seat: PlayerId,
    legal: &[ActionBody],
    attack: &ActionBody,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Known {
    let opp = seat.opponent();
    let attacks_first = |instance_id: &str| {
        legal.iter().any(
            |action| matches!(action, ActionBody::Attack { attacker_id, .. } if attacker_id == instance_id),
        ) && find_instance(state, instance_id)
            .is_some_and(|unit| has_keyword(&unit_view(state, unit).keywords, KeywordKind::Deft))
    };
    let switches: Vec<ActionBody> = legal
        .iter()
        .filter(|action| {
            matches!(action, ActionBody::SwitchPosition { instance_id } if !attacks_first(instance_id))
        })
        .cloned()
        .collect();
    let walls = wall_switches(state, opp, &switches);
    if walls.is_empty() || ready_gap(state, opp) <= 0.0 {
        return Known::Nothing;
    }
    let mut tries = vec![attack.clone()];
    tries.extend(walls.into_iter().take(AI_REPLY.defense_switches.max(0) as usize));
    if tries.len() < 2 {
        return Known::Nothing;
    }
    best_try(state, opp, &tries, false, counter, prices)
}

/// The ids of the cards the opponent holds unseen: its hand and its library, as sampled. A hand the seat's
/// own Ground Truth reveals is seen, not sampled, so it is left out and the reply may play it (R7235000); so is
/// each card revealed one at a time (R5865300), a hand card the seat saw among them (R7599000).
pub fn hidden_card_ids(state: &GameState, seat: PlayerId) -> IndexSet<String> {
    let opp = seat.opponent();
    let side = &state.players[opp];
    let hand_revealed = jackioh_engine::revealed_hand::hand_revealed_to(state, opp, seat);
    side.hand
        .iter()
        .filter(|card| {
            !hand_revealed && !jackioh_engine::revealed_hand::hand_card_revealed_to(state, card, seat)
        })
        .chain(side.library.iter())
        .map(|card| card.id.clone())
        .collect()
}

/// Simulates the opponent's reply turn by the reply rules until the seat's next main phase or prompt, or
/// game end; a turn out of `AI_REPLY.max_steps` is ended there (R4810000). Prompts get `best_auto_answer`.
/// `None` when the node counter runs out or cannot pay a step's surcharge (R4809000).
pub fn simulate_reply(
    state: &GameState,
    seat: PlayerId,
    counter: &dyn NodeCounter,
    hidden: &IndexSet<String>,
    prices: &Prices,
) -> Option<GameState> {
    let opp = seat.opponent();
    let mut current = state.clone();
    // R4810000: known plays and visible Activates so far, held to `AI_REPLY.play_steps`.
    let mut plays = 0;
    for taken in 0..AI_REPLY.max_steps + AI_REPLY.close_steps {
        if current.result.is_some() {
            return Some(current);
        }
        if let Some(pending) = &current.pending {
            // The seat's own prompt at its next turn start begins its next decision.
            if pending.player_id == seat && current.active == seat {
                return Some(current);
            }
            let answerer = pending.player_id;
            let Ok(next) =
                best_auto_answer(&current, answerer, AnswersTried::Drawn, counter, "reply", prices)?
            else {
                return Some(current);
            };
            current = next;
            continue;
        }
        if current.active != opp {
            return Some(current);
        }
        // R4810000: out of steps, the opponent ends its turn (a refused endTurn ends the reply here).
        if taken >= AI_REPLY.max_steps {
            if !counter.take() {
                return None;
            }
            let Ok(ended) = reduce_for(&current, opp, &ActionBody::EndTurn, counter)? else {
                return Some(current);
            };
            current = ended;
            continue;
        }

        let legal = legal_actions(&current, opp);
        // R4810000: past `AI_REPLY.play_steps` known plays and Activates, a step tries neither.
        let mut tried = Known::Nothing;
        if plays < AI_REPLY.play_steps {
            tried = known_play(&current, seat, &legal, hidden, counter, prices);
            if matches!(tried, Known::Nothing) {
                tried = visible_activation(&current, seat, &legal, hidden, counter, prices);
            }
            if matches!(tried, Known::Played(_)) {
                plays += 1;
            }
        }
        if matches!(tried, Known::Nothing) {
            tried = deft_switch(&current, seat, &legal, counter, prices);
        }
        match tried {
            Known::Cut => return None,
            Known::Played(played) => {
                current = *played;
                continue;
            }
            Known::Nothing => {}
        }

        // R5027000: one board read per step: do the attacks left reach the face together?
        let face_is_lethal = ready_gap(&current, opp) <= 0.0;
        let attack = ranked_attacks(&current, seat, &legal, face_is_lethal, prices)
            .into_iter()
            .next();
        // R4433000: no attack worth making, so a position switch; R4187000: facing lethal, a wall.
        let walled = match &attack {
            None => defense_switch(&current, seat, &legal, counter, prices),
            Some(best) => lethal_wall(&current, seat, &legal, best, counter, prices),
        };
        match walled {
            Known::Cut => return None,
            Known::Played(switched) => {
                current = *switched;
                continue;
            }
            Known::Nothing => {}
        }
        if !counter.take() {
            return None;
        }
        let step = attack.clone().unwrap_or(ActionBody::EndTurn);
        // R4809000: a step whose surcharge the counter cannot pay (`None`) cuts the reply.
        if let Ok(next) = reduce_for(&current, opp, &step, counter)? {
            current = next;
            continue;
        }
        // A refused attack ends the turn; a refused endTurn, the reply.
        if attack.is_none() || !counter.take() {
            return if attack.is_none() { Some(current) } else { None };
        }
        let Ok(ended) = reduce_for(&current, opp, &ActionBody::EndTurn, counter)? else {
            return Some(current);
        };
        current = ended;
    }
    Some(current)
}

/// R9457000: where the reply `after` leaves `seat`, a prompt of its own turn start answered at its best
/// (`own_prompt_answered`), so the turn start it holds up runs on to the seat's main phase. One it cannot
/// answer stays open; `None` once the counter is spent on it.
fn at_next_decision(
    after: GameState,
    seat: PlayerId,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Option<GameState> {
    let asked = after.result.is_none()
        && after.active == seat
        && after
            .pending
            .as_ref()
            .is_some_and(|pending| pending.player_id == seat);
    if !asked {
        return Some(after);
    }
    match own_prompt_answered(&after, seat, counter, prices) {
        Some((answered, _)) => Some(answered),
        None if counter.stopped_by() == StoppedBy::Exhausted => Some(after),
        None => None,
    }
}

/// Scores a closed line after opponent's reply, evaluated at next decision (`coming_mana`), the seat's own
/// start-of-turn prompt answered (R9457000). `None` when the counter ran out.
pub fn reply_score(
    end: &GameState,
    seat: PlayerId,
    root_turn: i32,
    counter: &dyn NodeCounter,
    hidden: &IndexSet<String>,
    prices: &Prices,
) -> Option<f64> {
    let status = line_status(end, seat, root_turn);
    // An ended game or the seat's own prompt keeps the static score (hand eval's).
    if matches!(status, LineStatus::Over | LineStatus::Open) {
        return Some(evaluate_priced(end, seat, NextSwing::Enemy, &AI_EVAL, prices));
    }
    let unspent = if status == LineStatus::Passed {
        end.players[seat].turn_log.unspent_at_end.unwrap_or(0)
    } else {
        0
    };
    let after = simulate_reply(end, seat, counter, hidden, prices)?;
    let after = at_next_decision(after, seat, counter, prices)?;
    let mut last = replied_score(end, &after, seat, unspent, prices);
    let mut score = last;
    // R8980000: the countdowns still waiting at the next decision are scored again, fired, the soonest
    // first, each group's gain at its own wait's share. A game that has ended leaves the later ones nothing.
    let waiting = waiting_countdowns(end, &after, seat);
    let mut over = after.result.is_some();
    for (count, wait) in countdown_groups(&waiting) {
        if over {
            break;
        }
        let fired = with_countdowns_due(end, seat, &waiting[..count]);
        let refired = simulate_reply(&fired, seat, counter, hidden, prices)?;
        let refired = at_next_decision(refired, seat, counter, prices)?;
        let next = replied_score(end, &refired, seat, unspent, prices);
        let share = (0..wait).fold(1.0, |share, _| share * AI_REPLY.countdown_share);
        score += share * (next - last);
        last = next;
        over = refired.result.is_some();
    }
    Some(score)
}

/// A passed line's score at `after`: the hand eval with whoever swings next, less the crystals left
/// `unspent`, plus what that Float brought its Float-discount cards at `end` (R3695000).
fn replied_score(end: &GameState, after: &GameState, seat: PlayerId, unspent: i32, prices: &Prices) -> f64 {
    let next = if after.active == seat {
        NextSwing::Seat
    } else {
        NextSwing::Enemy
    };
    // R844, §2.3: the coming refreshes count as the line's end priced them (`coming_mana`), whatever the
    // reply's refreshes spent (lost or moved by a rider) or set.
    let spent = if after.result.is_none() {
        coming_mana(end, seat, &AI_EVAL) - coming_mana(after, seat, &AI_EVAL)
    } else {
        0.0
    };
    evaluate_priced(after, seat, next, &AI_EVAL, prices) + spent - unspent_price(end) * f64::from(unspent)
        + float_credit(end, seat, unspent, &AI_EVAL)
}

/// A countdown still waiting once the opponent has replied (a public badge, R1181000, R169, R185).
struct WaitingCountdown {
    /// Its index in the line's end's `delayed`.
    index: usize,
    seq: u32,
    /// The turns it waits past its owner's next turn start.
    wait: i32,
}

/// R8980000: `end`'s countdowns still waiting at `after`, in the order they come due: the soonest first; on
/// equal waits the opponent's before `seat`'s, whose turn `after` stands in; then in creation order (R68).
fn waiting_countdowns(end: &GameState, after: &GameState, seat: PlayerId) -> Vec<WaitingCountdown> {
    let mut waiting: Vec<WaitingCountdown> = end
        .delayed
        .iter()
        .enumerate()
        .filter(|(_, entry)| has_countdown(entry))
        .filter_map(|(index, entry)| {
            let due = after
                .delayed
                .iter()
                .find(|left| left.id == entry.id)?
                .due_own_turn?;
            Some(WaitingCountdown {
                index,
                seq: entry.seq,
                wait: (due - after.players[entry.at.player].turns_started - 1).max(0),
            })
        })
        .collect();
    waiting.sort_by_key(|held| (held.wait, end.delayed[held.index].at.player == seat, held.seq));
    waiting
}

/// R8980000: `waiting` (soonest first) in groups of one wait, each as how many countdowns have fired once it
/// has and its wait. The last of `AI_REPLY.countdown_groups` takes every later one, at the farthest wait.
fn countdown_groups(waiting: &[WaitingCountdown]) -> Vec<(usize, i32)> {
    let mut groups: Vec<(usize, i32)> = Vec::new();
    for (index, held) in waiting.iter().enumerate() {
        let full = groups.len() >= AI_REPLY.countdown_groups;
        match groups.last_mut() {
            Some(group) if full || group.1 == held.wait => *group = (index + 1, held.wait),
            _ => groups.push((index + 1, held.wait)),
        }
    }
    groups
}

/// `end` with the countdowns `firing` (soonest first) due at `seat`'s next turn start, in that order: they
/// trade the `seq`s they hold, so no other effect due then moves among them (R8980000).
fn with_countdowns_due(end: &GameState, seat: PlayerId, firing: &[WaitingCountdown]) -> GameState {
    let mut fired = end.clone();
    let next_start = end.players[seat].turns_started + 1;
    let mut seqs: Vec<u32> = firing.iter().map(|held| held.seq).collect();
    seqs.sort_unstable();
    for (held, seq) in firing.iter().zip(seqs) {
        let entry = &mut fired.delayed[held.index];
        entry.seq = seq;
        entry.at = DelayedAt {
            phase: Phase::Start,
            player: seat,
        };
        entry.due_own_turn = Some(next_start);
        entry.not_before = None;
    }
    fired
}

#[cfg(test)]
mod tests {
    use jackioh_engine::PerPlayer;
    use jackioh_engine::config::{DECK_SIZE, HERO_HEALTH};
    use jackioh_engine::testkit::{Scenario, Value, json, scenario};
    use jackioh_engine::{ModifierExpiry, ModifierKind, PlayerModifier};

    use super::*;
    use crate::config::GREEDY_EVAL;
    use crate::deck::{AiDeckOptions, build_ai_deck};
    use crate::match_::{MatchConfig, MatchHooks, MatchSetup, SeatController, play_match};
    use crate::simulate::create_node_counter;

    /// C+ #13 Mommy Barker, Radiant a 4/2 Reborn.
    const BARKER: &str = "classicplus-013";
    /// #77 Professor Curvature, Radiant a vanilla 6/6.
    const CURVATURE: &str = "core-077";
    /// #8 Mr. Vanilla, a vanilla 4/4.
    const VANILLA: &str = "core-008";
    /// #67 Zoomerbin Oomen, a 1/2.
    const OOMEN: &str = "core-067";
    /// #20 Pointmaster, a 6/1 Rush, First Strike (Radiant 12/2, Divine Shield too).
    const POINTMASTER: &str = "core-020";
    /// M+ #7 Life Mage, Radiant doubling heals to its controller's hero (R1180003).
    const LIFE_MAGE: &str = "meditativeplus-007";
    /// C+ #22 Blood Moon, Radiant a face-up Field Trap converting enemy heals.
    const MOON: &str = "classicplus-022";
    /// M #22 Mind Games: a secret choice rewarded at the caster's next turn start; hands over a Fortify Mind.
    const MIND_GAMES: &str = "meditative-022";
    /// M #22.1 Fortify Mind: Temporary, a guess at the Mind Games; discarded, all three penalties.
    const FORTIFY: &str = "meditative-022-1";
    /// #5 Stockpile, kept in p1's hand so its turn does not end itself after the cast.
    const STOCKPILE: &str = "core-005";
    /// Mind Games' three choices, Fortify Mind's three guesses.
    const GUESSES: [&str; 3] = ["greed", "attack", "defend"];

    /// p1's `attacker` facing p2's Radiant Mommy Barker.
    fn facing_barker(attacker: Value) -> Scenario {
        jackioh_cards::register_all();
        scenario(json!({
            "p1": { "field": [attacker] },
            "p2": { "field": [{ "def": BARKER, "radiant": true }] },
        }))
    }

    /// Mommy Barker's Reborn body's worth (§4.5 step 4): its Radiant 4/2 at 1 health, no Reborn.
    fn barker_return() -> f64 {
        4.0 * AI_EVAL.attack + AI_EVAL.health
    }

    /// `setup`'s scenario with `keywords` granted to its Mr. Vanilla.
    fn vanilla_with(setup: Value, keywords: &[Keyword]) -> Scenario {
        jackioh_cards::register_all();
        let mut s = scenario(setup);
        s.card_mut(VANILLA).granted_keywords.extend_from_slice(keywords);
        s
    }

    /// Healing a 1v1 hero at `life` by `amount`, on `hero_value`'s curve.
    fn healed(life: i32, amount: i32) -> f64 {
        let start = f64::from(HERO_HEALTH);
        AI_EVAL.hero_health * ((f64::from(life + amount) * start).sqrt() - (f64::from(life) * start).sqrt())
    }

    #[test]
    fn a_kill_of_a_reborn_unit_is_worth_its_worth_less_its_one_health_return() {
        let s = facing_barker(json!({ "def": CURVATURE, "radiant": true }));
        let barker = s.card(BARKER);
        let trade = trade_value(s.state(), s.card(CURVATURE), &barker.id, Prices::NONE);
        assert!(trade.kills);
        let worth = unit_worth(s.state(), barker, &AI_EVAL, Prices::NONE);
        assert!(
            (trade.value - (worth - barker_return())).abs() < 1e-9,
            "{}",
            trade.value
        );
    }

    #[test]
    fn a_kill_of_a_unit_whose_reborn_is_spent_is_worth_its_whole_worth() {
        let mut s = facing_barker(json!({ "def": CURVATURE, "radiant": true }));
        s.card_mut(BARKER).reborn_spent = Some(true);
        let barker = s.card(BARKER);
        let trade = trade_value(s.state(), s.card(CURVATURE), &barker.id, Prices::NONE);
        assert!(trade.kills);
        let worth = unit_worth(s.state(), barker, &AI_EVAL, Prices::NONE);
        assert!((trade.value - worth).abs() < 1e-9, "{}", trade.value);
        assert!(
            (worth - (4.0 * AI_EVAL.attack + 2.0 * AI_EVAL.health)).abs() < 1e-9,
            "{worth}"
        );
    }

    #[test]
    fn a_dying_reborn_attacker_is_charged_its_worth_less_its_return() {
        jackioh_cards::register_all();
        let s = scenario(json!({
            "p1": { "field": [{ "def": BARKER, "radiant": true }] },
            "p2": { "field": [VANILLA] },
        }));
        let barker = s.card(BARKER);
        let vanilla = s.card(VANILLA);
        let trade = trade_value(s.state(), barker, &vanilla.id, Prices::NONE);
        assert!(trade.kills);
        let expected = unit_worth(s.state(), vanilla, &AI_EVAL, Prices::NONE)
            - (unit_worth(s.state(), barker, &AI_EVAL, Prices::NONE) - barker_return());
        assert!((trade.value - expected).abs() < 1e-9, "{}", trade.value);
    }

    /// M #86 Mayor Medinamogger, a 5/4 whose aura draws every target, an attack's among them (R1200).
    const MAYOR: &str = "meditative-086";

    /// R4792000: p2's ready Mayor's drawn attack can only hit p1's hero, at 5 health: the reply wins.
    #[test]
    fn r4792000_the_reply_swings_a_drawn_attack_and_ends_the_game() {
        jackioh_cards::register_all();
        let s = scenario(json!({
            "active": "p2",
            "p1": { "health": 5 },
            "p2": { "field": [MAYOR] },
        }));
        let state = s.state();
        let legal = legal_actions(state, PlayerId::P2);
        let drawn = ActionBody::Attack {
            attacker_id: s.card(MAYOR).id.clone(),
            target_id: jackioh_engine::config::RANDOM_ATTACK_TARGET.to_string(),
        };
        assert!(legal.contains(&drawn), "{legal:?}");
        let ranked = ranked_attacks(state, PlayerId::P1, &legal, false, Prices::NONE);
        assert_eq!(ranked, vec![drawn]);
        let after = simulate_reply(
            state,
            PlayerId::P1,
            &create_node_counter(200, None),
            &IndexSet::new(),
            Prices::NONE,
        )
        .expect("the reply is not cut");
        assert_eq!(
            after.result.and_then(|result| result.winner.player()),
            Some(PlayerId::P2)
        );
    }

    #[test]
    fn a_trample_kill_adds_the_excess_it_lands_on_the_hero() {
        let s = vanilla_with(
            json!({ "p1": { "field": [VANILLA] }, "p2": { "field": [OOMEN] } }),
            &[Keyword::Trample],
        );
        let trade = trade_value(s.state(), s.card(VANILLA), &s.card(OOMEN).id, Prices::NONE);
        assert!(trade.kills);
        let kill = kill_worth(s.state(), s.card(OOMEN), &AI_EVAL, Prices::NONE);
        // §4.4 step 9: 4 on a 2-health Oomen sends 2 on to p2's hero.
        let expected = kill + AI_REPLY.face_per_damage * 2.0;
        assert!((trade.value - expected).abs() < 1e-9, "{}", trade.value);
        assert!(trade.value > kill, "{}", trade.value);
    }

    #[test]
    fn an_indestructible_target_lets_no_trample_through() {
        let mut s = vanilla_with(
            json!({ "p1": { "field": [VANILLA] }, "p2": { "field": [OOMEN] } }),
            &[Keyword::Trample],
        );
        s.card_mut(OOMEN).granted_keywords.push(Keyword::Indestructible);
        let trade = trade_value(s.state(), s.card(VANILLA), &s.card(OOMEN).id, Prices::NONE);
        // §4.4 step 4: no damage, so no step 5 and no excess for step 9.
        assert!(!trade.kills);
        assert!(trade.value.abs() < 1e-9, "{}", trade.value);
    }

    #[test]
    fn a_lifesteal_hit_is_worth_the_heal_of_all_it_deals() {
        let s = vanilla_with(
            json!({ "p1": { "health": 10, "field": [VANILLA] }, "p2": { "field": [OOMEN] } }),
            &[Keyword::Lifesteal],
        );
        let trade = trade_value(s.state(), s.card(VANILLA), &s.card(OOMEN).id, Prices::NONE);
        assert!(trade.kills);
        // §4.4 step 5: all 4 dealt heal, not only the Oomen's 2 health.
        let expected = kill_worth(s.state(), s.card(OOMEN), &AI_EVAL, Prices::NONE) + healed(10, 4);
        assert!((trade.value - expected).abs() < 1e-9, "{}", trade.value);
    }

    #[test]
    fn a_trample_lifesteal_hit_heals_what_lands_on_the_unit_and_on_the_hero() {
        let s = vanilla_with(
            json!({
                "p1": { "health": 10, "field": [VANILLA] },
                "p2": { "armor": 1, "field": [OOMEN] },
            }),
            &[Keyword::Trample, Keyword::Lifesteal],
        );
        let trade = trade_value(s.state(), s.card(VANILLA), &s.card(OOMEN).id, Prices::NONE);
        assert!(trade.kills);
        // 2 land on the Oomen and 2 trample on, of which p2's Armor takes 1: 3 heal.
        let expected = kill_worth(s.state(), s.card(OOMEN), &AI_EVAL, Prices::NONE)
            + AI_REPLY.face_per_damage * 1.0
            + healed(10, 3);
        assert!((trade.value - expected).abs() < 1e-9, "{}", trade.value);
    }

    #[test]
    fn a_healing_multiplier_doubles_the_lifesteal_heal_it_prices() {
        let s = vanilla_with(
            json!({
                "p1": { "health": 10, "field": [VANILLA, { "def": LIFE_MAGE, "radiant": true }] },
                "p2": { "field": [OOMEN] },
            }),
            &[Keyword::Lifesteal],
        );
        let trade = trade_value(s.state(), s.card(VANILLA), &s.card(OOMEN).id, Prices::NONE);
        assert!(trade.kills);
        // R1180003: the Radiant Life Mage doubles the 4 healed.
        let expected = kill_worth(s.state(), s.card(OOMEN), &AI_EVAL, Prices::NONE) + healed(10, 8);
        assert!((trade.value - expected).abs() < 1e-9, "{}", trade.value);
    }

    #[test]
    fn a_lifesteal_hit_under_a_face_up_blood_moon_is_worth_self_damage() {
        let s = vanilla_with(
            json!({
                "p1": { "health": 10, "field": [VANILLA] },
                "p2": { "field": [OOMEN], "backrow": [{ "def": MOON, "radiant": true, "faceUp": true }] },
            }),
            &[Keyword::Lifesteal],
        );
        let trade = trade_value(s.state(), s.card(VANILLA), &s.card(OOMEN).id, Prices::NONE);
        assert!(trade.kills);
        // E8, R413: the 4 healed become 4 Pierce damage on p1's own hero instead.
        let expected = kill_worth(s.state(), s.card(OOMEN), &AI_EVAL, Prices::NONE)
            - reply_face_value(s.state(), PlayerId::P1, 4);
        assert!((trade.value - expected).abs() < 1e-9, "{}", trade.value);
        assert!(trade.value < 0.0, "{}", trade.value);
    }

    #[test]
    fn a_lifesteal_hit_under_a_live_heal_to_damage_modifier_is_worth_self_damage() {
        let mut s = vanilla_with(
            json!({ "p1": { "health": 10, "field": [VANILLA] }, "p2": { "field": [OOMEN] } }),
            &[Keyword::Lifesteal],
        );
        // A fired base-face Moon leaves a rest-of-turn converter on the healed hero's opponent.
        let turn = s.state().turn;
        s.state_mut().players[PlayerId::P2].mods.push(PlayerModifier {
            id: "moon".into(),
            expiry: ModifierExpiry::ThisTurn { turn },
            kind: ModifierKind::HealToDamage {
                converter_id: "moon".into(),
            },
        });
        let trade = trade_value(s.state(), s.card(VANILLA), &s.card(OOMEN).id, Prices::NONE);
        assert!(trade.kills);
        let expected = kill_worth(s.state(), s.card(OOMEN), &AI_EVAL, Prices::NONE)
            - reply_face_value(s.state(), PlayerId::P1, 4);
        assert!((trade.value - expected).abs() < 1e-9, "{}", trade.value);
        assert!(trade.value < 0.0, "{}", trade.value);
    }

    #[test]
    fn a_hidden_blood_moon_leaves_the_lifesteal_price_unchanged() {
        let s = vanilla_with(
            json!({
                "p1": { "health": 10, "field": [VANILLA] },
                "p2": { "field": [OOMEN], "backrow": [{ "def": MOON, "radiant": true, "faceUp": false }] },
            }),
            &[Keyword::Lifesteal],
        );
        let trade = trade_value(s.state(), s.card(VANILLA), &s.card(OOMEN).id, Prices::NONE);
        assert!(trade.kills);
        // R33, R1487000: a face-down card's text sleeps, so the trap stays unmodeled.
        let expected = kill_worth(s.state(), s.card(OOMEN), &AI_EVAL, Prices::NONE) + healed(10, 4);
        assert!((trade.value - expected).abs() < 1e-9, "{}", trade.value);
    }

    #[test]
    fn an_attacker_a_first_strike_defender_destroys_first_heals_nothing() {
        let s = vanilla_with(
            json!({ "p1": { "health": 10, "field": [VANILLA] }, "p2": { "field": [POINTMASTER] } }),
            &[Keyword::Lifesteal],
        );
        let trade = trade_value(s.state(), s.card(VANILLA), &s.card(POINTMASTER).id, Prices::NONE);
        // §4.3 step 1, R4171000: the Pointmaster's 6 destroys the Vanilla first: no damage, chip or heal.
        assert!(!trade.kills);
        let expected = -kill_worth(s.state(), s.card(VANILLA), &AI_EVAL, Prices::NONE);
        assert!((trade.value - expected).abs() < 1e-9, "{}", trade.value);
    }

    /// R4171000: no chip on a plain Pointmaster's 1 health, no pop of a Radiant one's Divine Shield.
    #[test]
    fn r4171000_a_blow_a_first_strike_defender_stops_earns_no_chip_and_no_shield_pop() {
        jackioh_cards::register_all();
        for (attacker, radiant) in [(VANILLA, false), (OOMEN, true)] {
            let s = scenario(json!({
                "p1": { "field": [attacker] },
                "p2": { "field": [{ "def": POINTMASTER, "radiant": radiant }] },
            }));
            let (unit, pointmaster) = (s.card(attacker), s.card(POINTMASTER));
            let read = fight(s.state(), unit, pointmaster);
            assert!(
                read.t.first_strike && !read.a.first_strike,
                "{attacker} into {POINTMASTER}"
            );
            assert_eq!(read.t.shield, radiant, "{attacker} into {POINTMASTER}");
            assert!(
                !read.lands && read.dies && !read.kills,
                "{attacker} into {POINTMASTER}"
            );
            assert_eq!((read.out.dealt, read.out.pops_shield), (0, false), "{attacker}");
            let trade = trade_value(s.state(), unit, &pointmaster.id, Prices::NONE);
            let expected = -kill_worth(s.state(), unit, &AI_EVAL, Prices::NONE);
            assert!(!trade.kills && !trade.splash_kills, "{attacker}");
            assert!(
                (trade.value - expected).abs() < 1e-9,
                "{attacker}: {} vs {expected}",
                trade.value
            );
        }
    }

    /// p1's Mr. Vanilla's `face_value` on p2's hero in `setup`, with Lifesteal and without.
    fn face_twins(setup: Value, face_is_lethal: bool) -> (Scenario, f64, f64) {
        let steal = vanilla_with(setup.clone(), &[Keyword::Lifesteal]);
        let plain = vanilla_with(setup, &[]);
        let steal_value = face_value(steal.state(), steal.card(VANILLA), PlayerId::P2, face_is_lethal);
        let plain_value = face_value(plain.state(), plain.card(VANILLA), PlayerId::P2, face_is_lethal);
        (steal, steal_value, plain_value)
    }

    #[test]
    fn a_lifesteal_hit_on_the_hero_is_worth_the_heal_of_all_it_deals() {
        let (s, steal, plain) = face_twins(json!({ "p1": { "health": 10, "field": [VANILLA] } }), false);
        assert!((plain - AI_REPLY.face_per_damage * 4.0).abs() < 1e-9, "{plain}");
        let heal = heal_worth(s.state(), PlayerId::P1, 4, &AI_EVAL);
        assert!(heal > 0.0 && (heal - healed(10, 4)).abs() < 1e-9, "{heal}");
        assert!((steal - plain - heal).abs() < 1e-9, "{steal} {plain}");
    }

    #[test]
    fn a_lifesteal_hit_on_the_hero_heals_what_the_heros_armor_leaves() {
        let (_, steal, plain) = face_twins(
            json!({ "p1": { "health": 10, "field": [VANILLA] }, "p2": { "armor": 1 } }),
            false,
        );
        // R5310000: the hit also wears p2's 1 Armor.
        let wear = AI_EVAL.hero_armor * AI_REPLY.face_per_damage;
        assert!(
            (plain - (AI_REPLY.face_per_damage * 3.0 + wear)).abs() < 1e-9,
            "{plain}"
        );
        assert!((steal - plain - healed(10, 3)).abs() < 1e-9, "{steal} {plain}");
    }

    #[test]
    fn a_lifesteal_hit_on_the_hero_under_a_face_up_blood_moon_is_worth_self_damage() {
        let (s, steal, plain) = face_twins(
            json!({
                "p1": { "health": 10, "field": [VANILLA] },
                "p2": { "backrow": [{ "def": MOON, "radiant": true, "faceUp": true }] },
            }),
            false,
        );
        assert!(steal < plain, "{steal} {plain}");
        let burn = reply_face_value(s.state(), PlayerId::P1, 4);
        assert!((plain - steal - burn).abs() < 1e-9, "{steal} {plain}");
    }

    #[test]
    fn a_lethal_lifesteal_hit_on_the_hero_scores_the_win_and_no_more() {
        let (_, steal, _) = face_twins(
            json!({ "p1": { "health": 10, "field": [VANILLA] }, "p2": { "health": 4 } }),
            false,
        );
        assert_eq!(steal.to_bits(), AI_EVAL.win.to_bits(), "{steal}");
        let (_, steal, _) = face_twins(json!({ "p1": { "health": 10, "field": [VANILLA] } }), true);
        assert_eq!(steal.to_bits(), AI_EVAL.win.to_bits(), "{steal}");
    }

    /// R5310000: what a point of Armor the hit wears off the hero is worth in `face_value`.
    fn wear() -> f64 {
        AI_EVAL.hero_armor * AI_REPLY.face_per_damage
    }

    /// `face_value` of p1's Mr. Vanilla, a 4/4 granted `keywords`, hitting p2's hero as `p2` says.
    fn vanilla_on_hero(p2: Value, keywords: &[Keyword]) -> f64 {
        let s = vanilla_with(json!({ "p1": { "field": [VANILLA] }, "p2": p2 }), keywords);
        face_value(s.state(), s.card(VANILLA), PlayerId::P2, false)
    }

    /// R5310000: Armor 4 takes a 4 whole and wears 1, worth `wear` (under a point of damage); Armor 3 lets
    /// 1 through and wears 1; no Armor, its 4.
    #[test]
    fn r5310000_a_hit_the_armor_takes_whole_is_worth_the_wear() {
        let whole = vanilla_on_hero(json!({ "armor": 4 }), &[]);
        assert!((whole - wear()).abs() < 1e-9, "{whole}");
        assert!(0.0 < whole && whole < AI_REPLY.face_per_damage, "{whole}");
        let through = vanilla_on_hero(json!({ "armor": 3 }), &[]);
        assert!(
            (through - (AI_REPLY.face_per_damage + wear())).abs() < 1e-9,
            "{through}"
        );
        let bare = vanilla_on_hero(json!({}), &[]);
        assert!((bare - AI_REPLY.face_per_damage * 4.0).abs() < 1e-9, "{bare}");
    }

    /// R5310000: no wear for a Pierce hit (R346), on Going Long's aura of Armor 2 or a hero immune to damage.
    #[test]
    fn r5310000_pierce_aura_armor_and_an_immune_hero_read_as_before() {
        let pierce = vanilla_on_hero(json!({ "armor": 3 }), &[Keyword::Pierce]);
        assert!((pierce - AI_REPLY.face_per_damage * 4.0).abs() < 1e-9, "{pierce}");
        let aura = vanilla_on_hero(json!({ "backrow": [{ "def": "core-084", "faceUp": true }] }), &[]);
        assert!((aura - AI_REPLY.face_per_damage * 2.0).abs() < 1e-9, "{aura}");
        let mut s = vanilla_with(json!({ "p1": { "field": [VANILLA] }, "p2": { "armor": 3 } }), &[]);
        s.state_mut().players[PlayerId::P2].mods.push(PlayerModifier {
            id: "r5310000-immune".into(),
            expiry: ModifierExpiry::Never,
            kind: ModifierKind::HeroImmune,
        });
        let immune = face_value(s.state(), s.card(VANILLA), PlayerId::P2, false);
        assert!(immune.abs() < 1e-9, "{immune}");
    }

    /// R5310000 (`armor_wear_read`); a Pierce hit wears none either.
    #[test]
    fn r5310000_the_wear_is_read_with_the_flag_and_off_in_greedy_eval() {
        let s = vanilla_with(json!({ "p1": { "field": [VANILLA] }, "p2": { "armor": 4 } }), &[]);
        let at = |pierce: bool, w: &EvalWeights| armor_wear_value(s.state(), PlayerId::P2, 4, pierce, w);
        assert!((at(false, &AI_EVAL) - wear()).abs() < 1e-9);
        let off = EvalWeights {
            armor_wear_read: false,
            ..AI_EVAL
        };
        assert!(at(false, &off).abs() < 1e-9);
        assert!(at(false, &GREEDY_EVAL).abs() < 1e-9);
        assert!(at(true, &AI_EVAL).abs() < 1e-9);
    }

    /// R5310000: p2's Mr. Vanilla into p1's hero behind its own Armor 4 is worth the wear alone (0, which
    /// `ranked_attacks` drops, with the flag off).
    #[test]
    fn r5310000_the_reply_keeps_a_hit_the_armor_takes_whole() {
        let s = vanilla_with(
            json!({ "active": "p2", "p1": { "armor": 4 }, "p2": { "field": [VANILLA] } }),
            &[],
        );
        let ranked = ranked_attacks(
            s.state(),
            PlayerId::P1,
            &legal_actions(s.state(), PlayerId::P2),
            false,
            Prices::NONE,
        );
        assert_eq!(ranked, vec![attack_of(&s, VANILLA, "hero-p1")]);
        let value = face_value(s.state(), s.card(VANILLA), PlayerId::P1, false);
        let wear = armor_wear_value(s.state(), PlayerId::P1, 4, false, &AI_EVAL);
        assert!(wear > 0.0 && (value - wear).abs() < 1e-9, "{value} {wear}");
    }

    /// p2's reply attacks at `health`, best first: its Lifesteal Mr. Vanilla and Radiant Professor
    /// Curvature (6/6) facing p1's Zoomerbin Oomen.
    fn reply_attack_order(health: i32) -> (Scenario, Vec<ActionBody>) {
        let s = vanilla_with(
            json!({
                "active": "p2",
                "p1": { "field": [OOMEN] },
                "p2": { "health": health, "field": [VANILLA, { "def": CURVATURE, "radiant": true }] },
            }),
            &[Keyword::Lifesteal],
        );
        let ranked = ranked_attacks(
            s.state(),
            PlayerId::P1,
            &legal_actions(s.state(), PlayerId::P2),
            false,
            Prices::NONE,
        );
        (s, ranked)
    }

    fn attack_of(s: &Scenario, attacker: &str, target_id: &str) -> ActionBody {
        ActionBody::Attack {
            attacker_id: s.card(attacker).id.clone(),
            target_id: target_id.to_owned(),
        }
    }

    #[test]
    fn at_low_life_both_lifesteal_hits_outrank_a_plain_face_hit() {
        // At 3 life the heal of 4 is worth about 5.00 wherever the Vanilla hits: on the hero 4 + 5.00,
        // on the Oomen its kill's 3.20 + 5.00, both above the Curvature's 6 on the face.
        let (s, ranked) = reply_attack_order(3);
        let oomen = s.card(OOMEN).id.clone();
        assert_eq!(
            ranked,
            vec![
                attack_of(&s, VANILLA, "hero-p1"),
                attack_of(&s, VANILLA, &oomen),
                attack_of(&s, CURVATURE, "hero-p1"),
                attack_of(&s, CURVATURE, &oomen),
            ]
        );
        // At full life the same heal is worth about 1.94, so the Curvature's 6 on the face comes first.
        let (s, ranked) = reply_attack_order(HERO_HEALTH);
        let oomen = s.card(OOMEN).id.clone();
        assert_eq!(
            ranked,
            vec![
                attack_of(&s, CURVATURE, "hero-p1"),
                attack_of(&s, VANILLA, "hero-p1"),
                attack_of(&s, VANILLA, &oomen),
                attack_of(&s, CURVATURE, &oomen),
            ]
        );
    }

    /// p2's turn after p1 cast Mind Games keeping `kept` secret, its Fortify Mind in p2's hand; and `hidden`,
    /// the ids p2 held unseen before it (so the Fortify Mind is known).
    fn mind_games_cast(kept: &str) -> (Scenario, IndexSet<String>) {
        jackioh_cards::register_all();
        let mut s = scenario(json!({
            "seed": "reply-fortify",
            "p1": { "hand": [MIND_GAMES, STOCKPILE], "library": [VANILLA, VANILLA, VANILLA], "mana": 10 },
            "p2": { "hand": [VANILLA], "library": [VANILLA, VANILLA, VANILLA], "mana": 10 },
        }));
        let hidden = hidden_card_ids(s.state(), PlayerId::P1);
        s.play(MIND_GAMES, json!({ "modes": [kept] })).end_turn();
        assert_eq!(s.state().active, PlayerId::P2, "{kept}: p2's turn");
        (s, hidden)
    }

    /// p2's candidate plays of its Fortify Mind, one per guess.
    fn fortify_plays(s: &Scenario) -> Vec<ActionBody> {
        let fortify = &s.card(FORTIFY).id;
        candidate_actions_in(
            s.state(),
            PlayerId::P2,
            legal_actions(s.state(), PlayerId::P2),
            Prices::NONE,
        )
        .into_iter()
        .filter(|action| matches!(action, ActionBody::Play { instance_id, .. } if instance_id == fortify))
        .collect()
    }

    /// Whether p1's Mind Games reward still waits.
    fn holds_reward(state: &GameState) -> bool {
        state
            .delayed
            .iter()
            .any(|entry| entry.owner == PlayerId::P1 && entry.resume.def_id == MIND_GAMES)
    }

    /// R3696001: judged after its turn ends, where cleanup's three penalties hit, not now, where no guess
    /// pays.
    #[test]
    fn r3696001_the_opponent_plays_the_fortify_mind_it_would_otherwise_discard() {
        for kept in GUESSES {
            let (s, hidden) = mind_games_cast(kept);
            let state = s.state();
            let guess = one_guess_per_card(state, PlayerId::P1, fortify_plays(&s));
            let now = best_try(
                state,
                PlayerId::P2,
                &guess,
                false,
                &create_node_counter(200, None),
                Prices::NONE,
            );
            assert!(
                matches!(now, Known::Nothing),
                "{kept}: judged now, the card is kept"
            );
            let legal = legal_actions(state, PlayerId::P2);
            let Known::Played(next) = known_play(
                state,
                PlayerId::P1,
                &legal,
                &hidden,
                &create_node_counter(200, None),
                Prices::NONE,
            ) else {
                panic!("{kept}: the Fortify Mind is played");
            };
            assert_eq!(next.active, PlayerId::P2, "{kept}");
            let fortify = &s.card(FORTIFY).id;
            assert!(
                next.players[PlayerId::P2]
                    .hand
                    .iter()
                    .all(|card| card.id != *fortify),
                "{kept}: the Fortify Mind left p2's hand"
            );
        }
    }

    /// The one guess is drawn before anything is weighed, so it is the same whichever choice the AI kept:
    /// it wins against exactly one (R864), and only there is the reward gone.
    #[test]
    fn r3696001_the_guess_is_the_same_whichever_choice_the_ai_kept_secret() {
        let mut drawn: Vec<ActionBody> = Vec::new();
        let mut cancelled = 0;
        for kept in GUESSES {
            let (s, hidden) = mind_games_cast(kept);
            let state = s.state();
            let plays = fortify_plays(&s);
            assert_eq!(plays.len(), 3, "{kept}: one play per guess");
            assert!(holds_reward(state), "{kept}: the reward waits");
            let one = one_guess_per_card(state, PlayerId::P1, plays);
            assert_eq!(one.len(), 1, "{kept}: one guess is tried");
            drawn.push(one[0].clone());
            let legal = legal_actions(state, PlayerId::P2);
            let Known::Played(next) = known_play(
                state,
                PlayerId::P1,
                &legal,
                &hidden,
                &create_node_counter(200, None),
                Prices::NONE,
            ) else {
                panic!("{kept}: the Fortify Mind is played");
            };
            if !holds_reward(&next) {
                cancelled += 1;
            }
        }
        assert!(drawn.iter().all(|play| *play == drawn[0]), "{drawn:?}");
        assert_eq!(cancelled, 1, "the one guess wins against one choice");
    }

    #[test]
    fn r3696001_a_revealed_secret_keeps_every_guess_and_other_worlds_draw_other_guesses() {
        let (mut s, _) = mind_games_cast("greed");
        let plays = fortify_plays(&s);
        let mut revealed = s.state().clone();
        for secret in revealed.secrets.iter_mut().flatten() {
            secret.revealed = Some(true);
        }
        assert_eq!(one_guess_per_card(&revealed, PlayerId::P1, plays.clone()), plays);
        let mut guesses: IndexSet<String> = IndexSet::new();
        for world in 0..30 {
            s.state_mut().seed = format!("w{world}");
            let one = one_guess_per_card(s.state(), PlayerId::P1, plays.clone());
            let [
                ActionBody::Play {
                    modes: Some(modes), ..
                },
            ] = one.as_slice()
            else {
                panic!("one guess with its mode: {one:?}");
            };
            guesses.insert(modes.join(","));
        }
        assert!(guesses.len() > 1, "{guesses:?}");
    }

    /// M #100 Greaser, a vanilla 7/7.
    const GREASER: &str = "meditative-100";
    /// #45 Deft Duelist, a 4/3 Charge with Deft.
    const DUELIST: &str = "core-045";

    /// R4433000: with `attack_switches` at 0, step 4 tries its switches to Defense alone; on, the
    /// Greaser's switch back follows them, never the Deft Duelist's (step 3's, R49).
    #[test]
    fn r4433000_attack_switches_at_zero_leave_the_tries_as_they_were() {
        jackioh_cards::register_all();
        let s = scenario(json!({
            "active": "p2",
            "p2": { "field": [
                VANILLA,
                { "def": GREASER, "position": "DEF" },
                { "def": DUELIST, "position": "DEF" },
            ] },
        }));
        let state = s.state();
        let legal = legal_actions(state, PlayerId::P2);
        let switch = |def_id: &str| ActionBody::SwitchPosition {
            instance_id: s.card(def_id).id.clone(),
        };
        assert!(legal.contains(&switch(DUELIST)));
        let before: Vec<ActionBody> = legal
            .iter()
            .filter(|action| {
                matches!(action, ActionBody::SwitchPosition { instance_id }
                    if find_instance(state, instance_id)
                        .is_some_and(|unit| unit_view(state, unit).position == Position::Atk))
            })
            .cloned()
            .collect();
        assert_eq!(before, vec![switch(VANILLA)]);
        assert_eq!(defense_switch_tries(state, &legal, 4, 0), before);
        assert_eq!(
            defense_switch_tries(state, &legal, 4, 4),
            vec![switch(VANILLA), switch(GREASER)]
        );
        assert_eq!(defense_switch_tries(state, &legal, 0, 4), vec![switch(GREASER)]);
    }

    /// S #52 Cannon mk3: "Activate: Deal 4 damage to an enemy Unit."
    const CANNON_V3: &str = "stinkyscape-052";
    /// S #56 Cannon mk4: "Activate: Deal 6 damage to an enemy Unit."
    const CANNON_V4: &str = "stinkyscape-056";
    /// S #60 Cannon mk5: "Activate: Deal 8 damage to an enemy Unit.", enough to destroy a Greaser.
    const CANNON_V5: &str = "stinkyscape-060";
    /// C #21 Turtinator: "Activate: Tribute another Unit. Deal damage equal to its Attack" to a Unit or hero.
    const TURTINATOR: &str = "classic-021";

    /// p1's row: four copies of `unit` in lanes 1 to 4 and a Greaser in lane 5.
    fn row(unit: Value) -> Value {
        let unit = if unit.is_string() {
            json!({ "def": unit })
        } else {
            unit
        };
        let mut row: Vec<Value> = (1..=4)
            .map(|lane| {
                let mut copy = unit.clone();
                copy["lane"] = json!(lane);
                copy
            })
            .collect();
        row.push(json!({ "def": GREASER, "lane": 5 }));
        Value::Array(row)
    }

    /// p2's turn with `p1`'s and `p2`'s sides, the seat p1.
    fn p2_to_act(p1: Value, p2: Value) -> Scenario {
        jackioh_cards::register_all();
        scenario(json!({ "active": "p2", "p1": p1, "p2": p2 }))
    }

    /// p1's unit in `lane`'s id.
    fn seat_unit(s: &Scenario, lane: i32) -> String {
        s.unit(PlayerId::P1, lane).expect("p1 holds a unit there").id
    }

    /// The one Activate in `legal` of `source` at `target` paid by `tributes`.
    fn aimed(
        legal: &[ActionBody],
        source: &str,
        target: Selection,
        tributes: Option<&[String]>,
    ) -> ActionBody {
        legal
            .iter()
            .find(|action| {
                matches!(action, ActionBody::Activate { instance_id, targets: Some(targets), tributes: paid, .. }
                    if instance_id == source && *targets == [target.clone()] && paid.as_deref() == tributes)
            })
            .cloned()
            .unwrap_or_else(|| panic!("{source} at {target:?} paid by {tributes:?} is legal: {legal:?}"))
    }

    /// `p2`'s visible tries at the seat p1.
    fn tries_of(state: &GameState) -> Vec<ActionBody> {
        visible_tries(
            state,
            PlayerId::P1,
            &legal_actions(state, PlayerId::P2),
            &hidden_card_ids(state, PlayerId::P1),
            Prices::NONE,
        )
    }

    /// R4515000: two Cannons facing four 3/6s and a Greaser in lane 5: each Cannon tries the Greaser first,
    /// then lane 1 (equal worths keep legal order).
    #[test]
    fn r4515000_both_cannons_are_dealt_at_the_lane_5_unit_first() {
        let s = p2_to_act(
            json!({ "field": row(json!({ "def": VANILLA, "statsOverride": { "attack": 3, "health": 6 } })) }),
            json!({ "field": [{ "def": CANNON_V3, "lane": 1 }, { "def": CANNON_V4, "lane": 2 }] }),
        );
        let state = s.state();
        let worth = |lane: i32| {
            let unit = s.unit(PlayerId::P1, lane).expect("p1 holds a unit there");
            unit_worth(state, &unit, &AI_EVAL, Prices::NONE)
        };
        for lane in 2..=4 {
            assert!((worth(lane) - worth(1)).abs() < 1e-9, "lane {lane}");
        }
        assert!(worth(5) > worth(1), "{} against {}", worth(5), worth(1));
        let legal = legal_actions(state, PlayerId::P2);
        let (v3, v4) = (s.card(CANNON_V3).id.clone(), s.card(CANNON_V4).id.clone());
        let at = |source: &str, lane: i32| {
            aimed(
                &legal,
                source,
                Selection::Instance {
                    instance_id: seat_unit(&s, lane),
                },
                None,
            )
        };
        assert_eq!(
            tries_of(state),
            vec![at(&v3, 5), at(&v4, 5), at(&v3, 1), at(&v4, 1)]
        );
    }

    /// R4515000: Turtinator, with two Units to tribute, hits the seat's hero once per Tribute set first,
    /// then the seat's Units once each, the Greaser's first, paid by the first set; the same hits paid by
    /// the second set wait behind.
    #[test]
    fn r4515000_every_hero_try_comes_first_and_a_second_tribute_set_of_a_pick_waits() {
        let s = p2_to_act(
            json!({ "field": [
                { "def": VANILLA, "statsOverride": { "attack": 1, "health": 2 }, "lane": 1 },
                { "def": VANILLA, "lane": 2 },
                { "def": GREASER, "lane": 3 },
            ] }),
            json!({ "field": [
                { "def": TURTINATOR, "lane": 1 },
                { "def": VANILLA, "lane": 2 },
                { "def": VANILLA, "lane": 3 },
            ] }),
        );
        let state = s.state();
        let worth = |lane: i32| {
            let unit = s.unit(PlayerId::P1, lane).expect("p1 holds a unit there");
            unit_worth(state, &unit, &AI_EVAL, Prices::NONE)
        };
        assert!(worth(1) < worth(2) && worth(2) < worth(3));
        let legal = legal_actions(state, PlayerId::P2);
        let hidden = hidden_card_ids(state, PlayerId::P1);
        let tries: Vec<ActionBody> = legal
            .iter()
            .filter(|action| visible_source(state, &hidden, action))
            .cloned()
            .collect();
        let at_hero: Vec<ActionBody> = tries
            .iter()
            .filter(|action| aim_of(state, PlayerId::P1, action) == Aim::SeatHero)
            .cloned()
            .collect();
        let paid_by = |action: &ActionBody| match action {
            ActionBody::Activate {
                tributes: Some(tributes),
                ..
            } => tributes.clone(),
            other => panic!("a Tribute is paid: {other:?}"),
        };
        let [first, second] = at_hero.as_slice() else {
            panic!("one hit on p1's hero per Tribute set: {at_hero:?}");
        };
        let (first, second) = (paid_by(first), paid_by(second));
        assert_ne!(first, second);
        let turtinator = s.card(TURTINATOR).id.clone();
        let at = |lane: i32, tributes: &[String]| {
            aimed(
                &legal,
                &turtinator,
                Selection::Instance {
                    instance_id: seat_unit(&s, lane),
                },
                Some(tributes),
            )
        };

        let ordered = ordered_tries(state, PlayerId::P1, tries, Prices::NONE);
        assert_eq!(ordered[..2], at_hero[..]);
        assert_eq!(ordered[2..5], [at(3, &first), at(2, &first), at(1, &first)]);
        let waits = ordered
            .iter()
            .position(|action| *action == at(3, &second))
            .expect("the second set's hit on the Greaser is still tried");
        assert!(waits > 4, "{waits}");

        assert_eq!(tries_of(state), ordered[..4]);
    }

    /// R4515000: a Cannon mk5 facing four 4/4s and a Greaser in lane 5 is tried four times, one node each,
    /// destroying the Greaser (a mk4's 6 leaves it standing).
    #[test]
    fn r4515000_a_step_tries_four_uses_and_destroys_the_lane_5_unit() {
        let s = p2_to_act(
            json!({ "field": row(json!(VANILLA)) }),
            json!({ "field": [CANNON_V5] }),
        );
        let state = s.state();
        let greaser = s.card(GREASER).id.clone();
        let tries = tries_of(state);
        assert_eq!(tries.len(), AI_REPLY.visible_activations as usize);
        let counter = create_node_counter(20, None);
        let Known::Played(after) = best_try(state, PlayerId::P2, &tries, false, &counter, Prices::NONE)
        else {
            panic!("the Cannon fires");
        };
        assert_eq!(counter.used(), tries.len(), "one node a try");
        let left = active_units_of(&after, PlayerId::P1);
        assert!(
            !left.iter().any(|unit| unit.id == greaser),
            "the Greaser is destroyed"
        );
    }

    /// R185: an unseen hand card of the opponent's.
    #[test]
    fn r4515000_the_tries_read_nothing_the_seat_cannot_see() {
        let s = p2_to_act(
            json!({ "field": row(json!(VANILLA)) }),
            json!({ "hand": [VANILLA], "field": [CANNON_V4] }),
        );
        let state = s.state();
        let mut twin = state.clone();
        twin.players[PlayerId::P2].hand[0].def_id = CANNON_V3.to_string();
        assert!(hidden_card_ids(state, PlayerId::P1).contains(&state.players[PlayerId::P2].hand[0].id));
        assert_eq!(tries_of(state), tries_of(&twin));
    }

    /// VG #28 Tension Bow, VG #42 Storm Crown and S+ #107, whose attack sweeps the lanes about it.
    const TENSION_BOW: &str = "vainglorious-028";
    const STORM_CROWN: &str = "vainglorious-042";
    const SWEEPER: &str = "stinkyscapeplus-107";
    const PROJECTOR: &str = "stinkyscapeplus-042";
    const SURE: Keyword = Keyword::Crit { n: 100 };
    const EVEN: Keyword = Keyword::Crit { n: 50 };

    /// p1's Mr. Vanilla as an `attack`/9 with `keywords`, over `backrow`, against `p2`.
    fn striker(attack: i32, keywords: &[Keyword], backrow: Value, p2: Value) -> Scenario {
        let unit = json!({ "def": VANILLA, "lane": 3, "statsOverride": { "attack": attack, "health": 9 } });
        let p1 = json!({ "health": 20, "field": [unit], "backrow": backrow });
        let mut s = vanilla_with(json!({ "p1": p1, "p2": p2 }), keywords);
        for player in [PlayerId::P1, PlayerId::P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn face_of(s: &Scenario) -> f64 {
        face_value(s.state(), s.card(VANILLA), PlayerId::P2, false)
    }

    fn face_with(attack: i32, keywords: &[Keyword], p2: Value) -> f64 {
        face_of(&striker(attack, keywords, json!([]), p2))
    }

    fn assert_close(read: f64, expected: f64) {
        assert!((read - expected).abs() < 1e-9, "{read} vs {expected}");
    }

    fn a_unit(attack: i32, health: i32, lane: i32) -> Value {
        json!({ "def": OOMEN, "lane": lane, "statsOverride": { "attack": attack, "health": health } })
    }

    #[test]
    fn r9321000_a_sure_crit_on_the_hero_is_worth_a_pierce_hit_of_twice_the_attack() {
        for p2 in [
            json!({}),
            json!({ "armor": 4 }),
            json!({ "armor": 4, "backrow": [{ "def": PROJECTOR, "faceUp": true }] }),
        ] {
            for more in [vec![], vec![Keyword::Lifesteal]] {
                let with = |keyword: Keyword| [vec![keyword], more.clone()].concat();
                let crit = face_with(4, &with(SURE), p2.clone());
                let pierce = face_with(8, &with(Keyword::Pierce), p2.clone());
                assert_eq!(crit.to_bits(), pierce.to_bits(), "{crit} vs {pierce} on {p2}");
                assert!(crit > face_with(4, &more, p2.clone()), "{crit} on {p2}");
            }
        }
        // A sure crit leans on no luck: lethal, it is the win.
        assert_close(face_with(4, &[SURE], json!({ "health": 8 })), AI_EVAL.win);
    }

    /// Into Armor 3 a 4 deals 1 and wears 1, its crit 8; an averaged attack of 6 would deal 3.
    #[test]
    fn r9321000_a_chance_crit_on_the_hero_is_the_mean_of_its_two_hits() {
        let armored = json!({ "armor": 3 });
        let read = face_with(4, &[EVEN], armored.clone());
        let point = AI_REPLY.face_per_damage;
        assert_close(read, ((point + wear()) + 8.0 * point) / 2.0);
        let averaged = face_with(6, &[], armored);
        assert!((read - averaged).abs() > 0.5 * point, "{read} vs {averaged}");
    }

    #[test]
    fn r9321000_a_chance_crit_that_would_be_lethal_is_no_share_of_the_win() {
        let point = AI_REPLY.face_per_damage;
        assert_close(face_with(4, &[EVEN], json!({ "health": 8 })), 6.0 * point);
        assert_close(face_with(4, &[EVEN], json!({ "health": 4 })), AI_EVAL.win);

        // A Trample 4 into a 2/3 sends the hero 1, its crit 5.
        let trade_at = |health: i32| {
            let p2 = json!({ "health": health, "field": [a_unit(2, 3, 3)] });
            let s = striker(4, &[EVEN, Keyword::Trample], json!([]), p2);
            let target = &s.card(OOMEN).id;
            let mean = trade_value(s.state(), s.card(VANILLA), target, Prices::NONE).value;
            let (plain, wins) = trade_value_as(s.state(), s.card(VANILLA), target, Prices::NONE, false);
            (mean, plain.value, wins)
        };
        let (mean, plain, wins) = trade_at(5);
        assert!(!wins);
        assert_close(mean - plain, 2.0 * point);
        let (mean, plain, wins) = trade_at(1);
        assert!(wins && mean > AI_EVAL.win / 2.0, "{mean}");
        assert_eq!(mean.to_bits(), plain.to_bits());
    }

    #[test]
    fn r9321000_a_tension_bow_counts_for_the_first_attack_only() {
        let point = AI_REPLY.face_per_damage;
        // Base, then Radiant: 1 more before the doubling. Storm Crown: 5 more with Pierce, no crit.
        for (rider, radiant, armor, hit) in [
            (TENSION_BOW, false, 0, 8),
            (TENSION_BOW, true, 0, 10),
            (TENSION_BOW, true, 3, 10),
            (STORM_CROWN, false, 3, 9),
        ] {
            let backrow = json!([{ "def": rider, "radiant": radiant, "faceUp": true }]);
            let board = || striker(4, &[], backrow.clone(), json!({ "armor": armor }));
            let mut s = board();
            assert_close(face_of(&s), f64::from(hit) * point);
            let mut played = board();
            played.attack(VANILLA, "hero");
            assert_eq!(
                played.state().players[PlayerId::P2].hero.health,
                HERO_HEALTH - hit
            );

            let turn = s.state().turn;
            s.card_mut(rider).memory.insert(
                jackioh_engine::items::FIRST_ATTACK_RIDDEN_KEY.to_string(),
                json!(turn),
            );
            let spent = face_of(&s);
            assert_eq!(
                spent.to_bits(),
                face_with(4, &[], json!({ "armor": armor })).to_bits()
            );
        }
    }

    /// The excess the trade reads for p1's `attacker` into `target`, and what the engine deals the hero.
    fn excess_read_and_dealt(mut s: Scenario, attacker: &str, target: &str) -> (i32, i32) {
        let unit = s.card(attacker).clone();
        let read = fight(s.state(), &unit, s.card(target));
        assert!(read.lands && !read.combat.strike.is_plain(s.state(), &unit));
        let read = trampled_excess(
            s.state(),
            &unit,
            s.card(target),
            &read.a.view.keywords,
            &read.combat,
        );
        let before = s.state().players[PlayerId::P2].hero.health;
        s.attack(attacker, target);
        (read, before - s.state().players[PlayerId::P2].hero.health)
    }

    #[test]
    fn r9321000_a_sure_crit_tramples_its_doubled_excess_onto_the_hero() {
        let one = || json!({ "armor": 2, "field": [a_unit(2, 3, 3)] });
        let s = striker(4, &[SURE, Keyword::Trample], json!([]), one());
        assert_eq!(excess_read_and_dealt(s, VANILLA, OOMEN), (5, 5));
        // As a Pierce 8's, priced and all.
        let trade = |attack: i32, keyword: Keyword| {
            let s = striker(attack, &[keyword, Keyword::Trample], json!([]), one());
            trade_value(s.state(), s.card(VANILLA), &s.card(OOMEN).id, Prices::NONE).value
        };
        assert_close(trade(4, SURE), trade(8, Keyword::Pierce));

        // A Radiant Bow's own Trample: (4 + 1) x 2 less 3.
        let bow = |radiant: bool| json!([{ "def": TENSION_BOW, "radiant": radiant, "faceUp": true }]);
        let s = striker(4, &[], bow(true), one());
        assert_eq!(excess_read_and_dealt(s, VANILLA, OOMEN), (7, 7));

        // The rider's crit is the blow's alone: 10 less 2 with Pierce, then a splash of 5 less 2 into Armor 2.
        let two = json!({ "armor": 2, "field": [a_unit(1, 2, 3), { "def": CURVATURE, "lane": 4,
            "statsOverride": { "attack": 1, "health": 2 } }] });
        let s = striker(5, &[Keyword::Cleave, Keyword::Trample], bow(false), two.clone());
        assert_eq!(excess_read_and_dealt(s, VANILLA, OOMEN), (9, 9));
        // A sure crit is every hit's.
        let s = striker(5, &[SURE, Keyword::Cleave, Keyword::Trample], json!([]), two);
        assert_eq!(excess_read_and_dealt(s, VANILLA, OOMEN), (16, 16));
    }

    /// A Trample sweeper that surely crits: its hit on the hero and each swept Unit's excess, as dealt.
    #[test]
    fn r9321000_a_critting_sweep_sends_its_doubled_excesses_too() {
        jackioh_cards::register_all();
        let board = || {
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": SWEEPER, "lane": 3,
                    "statsOverride": { "attack": 2, "health": 9 } }] },
                "p2": { "armor": 2, "field": [a_unit(1, 2, 3), { "def": CURVATURE, "lane": 4,
                    "statsOverride": { "attack": 1, "health": 2 } }] },
            }));
            for player in [PlayerId::P1, PlayerId::P2] {
                s.state_mut().players[player].auto_end_turn = Some(false);
            }
            s.card_mut(SWEEPER)
                .granted_keywords
                .extend([SURE, Keyword::Trample]);
            s
        };
        let mut s = board();
        let read = hero_hit(s.state(), s.card(SWEEPER), PlayerId::P2, false).damage;
        assert!(read > 4, "the sweep's excess is in {read}");
        s.attack(SWEEPER, "hero");
        assert_eq!(s.state().players[PlayerId::P2].hero.health, HERO_HEALTH - read);
        let (read, dealt) = excess_read_and_dealt(board(), SWEEPER, OOMEN);
        assert_eq!(read, dealt);
    }

    /// R9320000's raise, S #136 Magic Module's +2, joins each hit once and before its double: the blow's, a
    /// splash's, and a swept Unit's after its weight.
    #[test]
    fn r9321000_a_raised_crit_sends_each_excess_raised_once() {
        const MAGIC_MODULE: &str = "stinkyscape-136";
        jackioh_cards::register_all();
        let mut scripts = jackioh_cards::scripts_of();
        for def in [VANILLA, SWEEPER] {
            let affected = scripts.get_mut(def).expect("shipped scripts");
            for script in [&mut affected.base, &mut affected.radiant] {
                script
                    .static_flags
                    .get_or_insert_with(Default::default)
                    .affected_by_spell_damage = Some(true);
            }
        }
        jackioh_engine::testkit::register_scripts(scripts);
        for (attacker, granted, backrow) in [
            (VANILLA, vec![SURE, Keyword::Cleave, Keyword::Trample], json!([])),
            (
                VANILLA,
                vec![Keyword::Cleave, Keyword::Trample],
                json!([{ "def": TENSION_BOW, "faceUp": true }]),
            ),
            (SWEEPER, vec![SURE, Keyword::Trample], json!([])),
        ] {
            let mut s = scenario(json!({
                "p1": { "field": [
                    { "def": attacker, "lane": 3, "statsOverride": { "attack": 3, "health": 9 } },
                    { "def": MAGIC_MODULE, "lane": 5 },
                ], "backrow": backrow },
                "p2": { "armor": 1, "field": [a_unit(1, 2, 3), { "def": CURVATURE, "lane": 4,
                    "statsOverride": { "attack": 1, "health": 2 } }] },
            }));
            for player in [PlayerId::P1, PlayerId::P2] {
                s.state_mut().players[player].auto_end_turn = Some(false);
            }
            s.card_mut(attacker).granted_keywords.extend(granted.clone());
            let (read, dealt) = excess_read_and_dealt(s, attacker, OOMEN);
            assert_eq!(read, dealt, "{attacker} with {granted:?}");
            // The blow alone: (3 + 2) x 2 less 2.
            assert!(read > 8, "{attacker}: a second hit's excess is in {read}");
        }
    }

    /// `face_value` as it was before R9321000, for an attack that is not lethal by `face_is_lethal`.
    fn face_value_before(state: &GameState, attacker: &CardInstance, defender: PlayerId) -> f64 {
        let view = unit_view(state, attacker);
        let pierce = jackioh_engine::pierces(state, Some(attacker), None);
        if let Some(kind) = converts_to(state, attacker) {
            let struck = subsystems::projected_hero_damage(state, defender, view.attack, pierce);
            return AI_REPLY.face_per_damage
                * AI_EVAL.hero_affliction
                * f64::from(hero_ticks_added(state, defender, kind, struck, &AI_EVAL));
        }
        let damage = subsystems::projected_damage(state, attacker, &AttackTarget::Hero { player: defender });
        let mut hit = reply_face_value(state, defender, damage);
        if hit >= AI_EVAL.win {
            return hit;
        }
        hit += armor_wear_value(state, defender, view.attack, pierce, &AI_EVAL);
        if damage < effective_life(state, defender) {
            let (burn, toxic) = riders_of(state, attacker).after(damage);
            if burn > 0 || toxic > 0 {
                hit += AI_REPLY.face_per_damage
                    * AI_EVAL.hero_affliction
                    * f64::from(hero_ticks_added_by(state, defender, burn, toxic, &AI_EVAL));
            }
        }
        if has_keyword(&view.keywords, KeywordKind::Lifesteal) {
            hit += lifesteal_value(state, attacker.controller, damage);
        }
        hit
    }

    /// The seeded games compared, and the least hits on a hero and on a Unit they must hold.
    const UNCRITTED_GAMES: usize = 6;
    const UNCRITTED_MIN_HITS: usize = 50;

    /// Every state of a game §10.7's random policy plays from `seed`.
    fn seeded_states(seed: &str) -> Vec<GameState> {
        let deck = |seat: &str| {
            let options = AiDeckOptions {
                banned: Some(vec![]),
                gated_sets: Some(vec![]),
                ..AiDeckOptions::default()
            };
            build_ai_deck(
                &mut Rng::new(&format!("{seed}:deck:{seat}"), 0),
                DECK_SIZE,
                &options,
            )
        };
        let config = MatchConfig {
            seed: seed.to_string(),
            decks: (deck("p1"), deck("p2")),
            handicaps: None,
            controllers: PerPlayer {
                p1: SeatController::Random,
                p2: SeatController::Random,
            },
            max_actions: None,
            setup: MatchSetup::default(),
        };
        let mut states: Vec<GameState> = Vec::new();
        let mut hooks = MatchHooks {
            after_action: Some(Box::new(
                |_before: &GameState, after: &GameState, _seat: PlayerId, _action: &ActionBody| {
                    states.push(after.clone());
                },
            )),
            ..MatchHooks::default()
        };
        play_match(&config, &mut hooks);
        drop(hooks);
        states
    }

    /// Every legal attack of a few seeded random games without a crit or a rider is worth what it was, and
    /// the excess walk, the attacker granted Trample, reads the engine's own projection.
    #[test]
    fn r9321000_without_a_crit_or_a_rider_the_values_are_as_before() {
        use jackioh_engine::attack_target_of;
        jackioh_cards::register_all();
        let (mut faces, mut trades) = (0, 0);
        for game in 0..UNCRITTED_GAMES {
            for state in seeded_states(&format!("r9321000:{game}")) {
                let seat = state.active;
                for action in legal_actions(&state, seat) {
                    let ActionBody::Attack {
                        attacker_id,
                        target_id,
                    } = &action
                    else {
                        continue;
                    };
                    let (Some(attacker), Some(target)) = (
                        find_instance(&state, attacker_id),
                        attack_target_of(&state, target_id),
                    ) else {
                        continue;
                    };
                    let keywords = unit_view(&state, attacker).keywords;
                    if chance_crit_odds(&state, attacker) > 0.0
                        || !StrikeRead::of(&state, attacker, &keywords, false).is_plain(&state, attacker)
                    {
                        continue;
                    }
                    let AttackTarget::Unit { instance } = &target else {
                        let read = face_value(&state, attacker, seat.opponent(), false);
                        let before = face_value_before(&state, attacker, seat.opponent());
                        assert_eq!(read.to_bits(), before.to_bits(), "{action:?}: {read} vs {before}");
                        faces += 1;
                        continue;
                    };
                    let mut trampler = attacker.clone();
                    trampler.granted_keywords.push(Keyword::Trample);
                    let read = fight(&state, &trampler, instance);
                    if !read.lands {
                        continue;
                    }
                    let walked =
                        trampled_excess(&state, &trampler, instance, &read.a.view.keywords, &read.combat);
                    let projected = subsystems::projected_damage(&state, &trampler, &target);
                    assert_eq!(walked, projected, "{action:?}");
                    trades += 1;
                }
            }
        }
        assert!(
            faces >= UNCRITTED_MIN_HITS && trades >= UNCRITTED_MIN_HITS,
            "{faces} {trades}"
        );
    }
}
