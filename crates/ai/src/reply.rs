//! The opponent's reply (SPEC §9.9, https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md "The opponent's reply"). A line that passes
//! the turn is worth what remains after the opponent answers, scored one turn deeper.
//!
//! Rule order:
//! 1. Play handed cards (e.g. bounced units); one drawn guess at a secret of the seat's, and every play
//!    judged after the turn's end while a handed card would be discarded there (R3696001).
//! 2. Face-up activations (up to AI_REPLY.visible_activations): the seat's hero first, then dealt over
//!    every source and ability at the seat's most valuable cards (R4515000).
//! 3. Static trades: best value attack (lethal, kill, trade up, face; Deft trials R49).
//! 4. Defense switches up to AI_REPLY.defense_switches (#1696), and switches back to Attack of units
//!    without Deft up to AI_REPLY.attack_switches (R4433000); facing lethal, walls weighed against the
//!    best attack (R4187000).
//!
//! Known plays and activations take at most AI_REPLY.play_steps of the turn's AI_REPLY.max_steps
//! steps, so the attacks keep the rest; a turn whose steps run out is ended in up to
//! AI_REPLY.close_steps more (R4810000).
//!
//! Step evaluation uses real `reduce` calls (catching unwinds, SURFACE §4.4.9). Countdowns
//! waiting where reply ends are blended via `AI_REPLY.countdown_share` (#1995, R1181000).

use std::cmp::Ordering;
use std::panic::{AssertUnwindSafe, catch_unwind};

use indexmap::{IndexMap, IndexSet};
use jackioh_engine::afflictions::Affliction;
use jackioh_engine::{
    Action, ActionBody, AttackTarget, CardInstance, DelayedAt, GameState, KeywordKind, Phase, PlayerId,
    Position, Rng, SECRET_KEY, Selection, active_units_of, burn_on, card_keywords, converts_to,
    effective_life, find_instance, has_countdown, has_keyword, legal_actions, pierces, reduce_unpiloted,
    riders_of, secret_of, subsystems, takes_strike_back, temporary_number, toxic_on, unit_view,
};

use crate::candidates::{
    Blow, Exchange, Side, blow, candidate_actions_in, cleaved_neighbours, exchange, front_value, side_of,
    wall_switches,
};
use crate::config::{AI_EVAL, AI_GUESS_SEED, AI_REPLY, EvalWeights};
use crate::evaluate::{
    NextSwing, Prices, coming_mana, evaluate_priced, float_credit, heal_converted, heal_worth,
    hero_ticks_added, hero_ticks_added_by, kill_worth, unit_worth,
};
use crate::lethal::{deft_ready_switch, ready_gap};
use crate::simulate::{
    AnswersTried, LineStatus, SimStep, best_auto_answer, charge_announced, line_status, note_sim_panic,
    ranks_every_card, simulate, surcharge_nodes,
};
use crate::types::NodeCounter;

/// `trade_value`'s answer: what an attack is worth to the static trader, whether its strike kills
/// the target and whether its Cleave splash kills a neighbour.
pub(crate) struct Trade {
    pub(crate) value: f64,
    pub(crate) kills: bool,
    pub(crate) splash_kills: bool,
}

/// §4.4 step 8: what a Lifesteal hit's heal of `amount` is worth to `healer`: `heal_worth` on the hero
/// curve, or, when a heal converter turns it into damage (E8, R413), minus that much Pierce damage on
/// `healer`'s own hero (#3858).
fn lifesteal_value(state: &GameState, healer: PlayerId, amount: i32) -> f64 {
    if heal_converted(state, healer) {
        // E8, R413: the heal becomes that much Pierce damage on the healing hero instead,
        // on the stated amount (`damage.rs`: a replaced heal is never multiplied), ignoring
        // Armor, so `reply_face_value` without `projected_hero_damage`'s Armor pass.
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
    /// The attacker's blow on the target: nothing when a First Strike defender destroys the attacker
    /// first (§4.3 step 1, R4171000).
    pub(crate) out: Blow,
    /// The target's strike back on the attacker: nothing when none reaches it (R783000) or a First Strike
    /// attacker destroys the target first (§4.3 step 1).
    pub(crate) back: Blow,
    /// Whether the blow destroys the target: never when a First Strike defender destroys the attacker
    /// first.
    pub(crate) kills: bool,
    /// Whether the strike back destroys the attacker (or exiles it, R4065001): never when a First Strike
    /// attacker destroys the target first.
    pub(crate) dies: bool,
    /// Whether the blow lands at all (§4.3 step 1).
    pub(crate) lands: bool,
}

/// §4.3 for `attacker` hitting the Unit `target`: each blow through `blow` (its cap included, R2179005),
/// First Strike deciding who strikes first and no strike back on a Ranged attacker unless the target is
/// Ranged too (R783000).
pub(crate) fn fight(state: &GameState, attacker: &CardInstance, target: &CardInstance) -> Fight {
    let a = side_of(state, attacker);
    let t = side_of(state, target);
    // R1120, R1283: each strike as the combat reads it, the bonus and the lane multiplier included.
    let combat = exchange(state, attacker, &a.view, target, &t.view);
    let mut out = blow(&a, combat.hit, combat.poisonous, &t);
    let mut back = if takes_strike_back(state, attacker, target) {
        blow(&t, combat.strike_back, t.poisonous, &a)
    } else {
        Blow::default()
    };
    // §4.3 step 1: a First Strike attacker that destroys its target first takes no strike back.
    if a.first_strike && !t.first_strike && out.kills {
        back = Blow::default();
    }
    // §4.3 step 1, R4171000: an attacker a First Strike defender destroys first strikes nothing at all.
    let lands = !(t.first_strike && !a.first_strike && back.kills);
    if !lands {
        out = Blow::default();
    }
    Fight {
        a,
        t,
        combat,
        kills: out.kills,
        dies: back.kills,
        out,
        back,
        lands,
    }
}

/// R4064001, R5229000: what `burn` more Burn and `toxic` more Toxic cost `unit`, as `afflicted` prices its
/// counters (R3822000): the worth it loses with them on.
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

/// R4064001: what `amount` more of `kind` costs `unit` (`counters_price`). A hit that Burns or is Toxic
/// instead is worth this to its striker.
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

/// R5229000, §4.4 step 7: what a blow's riders, `burn` more Burn and `toxic` more Toxic, cost `unit` once
/// the blow has dealt it `dealt` and left it standing (`counters_price` of the unit as the blow leaves
/// it), so a Burn that finishes what the hit started reads as the kill it becomes at the turn's end.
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

/// The opponent's static value of `attacker` hitting `target` (§4.3): what killing the target removes
/// (`kill_worth`, #1796; its whole `unit_worth` when the attacker exiles what it damages, R4065001), less
/// what its own death removes when it dies too (its whole `unit_worth` when the target's strike back
/// exiles it), with First Strike deciding who strikes first and no strike back on a Ranged attacker
/// unless the target is Ranged too (R783000). A hit that kills nothing is worth a little per point dealt,
/// so a second attacker can finish what the first started; an attacker a First Strike defender destroys
/// first deals nothing and pops nothing, so it is worth only its own loss (R4171000). A Cleave splash is
/// priced at `AI_REPLY.cleave_share` of what it kills or unshields (R63), its neighbours the engine's
/// (`cleaved_neighbours`: a GIGA in both its lanes, R3546001, R4257000), a Trample excess as a face hit
/// and a Lifesteal heal by `heal_worth` (#1820). With
/// `AI_EVAL.pool_and_conversion_read`, a blow that Burns or is Toxic instead kills nothing and heals
/// nothing and is worth its counter (`counter_price`, R4064001), and the target side's damage pools soak
/// the blow, then its splashes (R4064000); with `AI_EVAL.damage_rider_read` too, a blow, a strike back or
/// a splash that leaves its unit standing is worth, or costs, the Burn and the Toxic its striker's riders
/// add (`riders_price`, §4.4 step 7, R5229000). The move order reads `kills` and `splash_kills` too
/// (`candidates.rs`'s even trades, #1779, #1821).
pub(crate) fn trade_value(
    state: &GameState,
    attacker: &CardInstance,
    target_id: &str,
    prices: &Prices,
) -> Trade {
    let Some(target) = find_instance(state, target_id) else {
        return Trade {
            value: f64::NEG_INFINITY,
            kills: false,
            splash_kills: false,
        };
    };
    let Fight {
        a,
        t,
        combat,
        out,
        back,
        kills,
        dies,
        lands,
    } = fight(state, attacker, target);
    // §4.4 step 5: a Trample attacker's hit counts on a unit only up to its health, the rest being step
    // 9's hit on the hero.
    let trample = has_keyword(&a.view.keywords, KeywordKind::Trample);
    let on_unit = |dealt: i32, to: &Side| {
        if trample {
            dealt.min(to.view.health.max(0))
        } else {
            dealt
        }
    };

    // R63: the splash belongs to the attack, so it lands whenever the strike does — every case but
    // the defender-first one above, where the attacker is destroyed before it strikes at all.
    let mut cleave_value = 0.0;
    let mut splashed = 0;
    let mut splash_kills = false;
    if has_keyword(&a.view.keywords, KeywordKind::Cleave) && lands {
        // R4064000: the blow spent the target side's pools first; each splash spends what it left.
        let mut pool = t.pool - out.soaked;
        for neighbour in cleaved_neighbours(state, attacker, target) {
            let mut n = side_of(state, &neighbour);
            n.pool = pool;
            let splash = blow(&a, combat.splash, combat.poisonous, &n);
            pool -= splash.soaked;
            splashed += on_unit(splash.dealt, &n);
            if splash.kills {
                splash_kills = true;
                cleave_value += AI_REPLY.cleave_share * unit_worth(state, &neighbour, &AI_EVAL, prices);
            } else if splash.pops_shield {
                cleave_value += AI_REPLY.cleave_share * AI_EVAL.keyword.divine_shield;
            } else if let Some(kind) = a.converts {
                cleave_value +=
                    AI_REPLY.cleave_share * counter_price(state, &neighbour, kind, splash.converted, prices);
            } else {
                // R5229000: a splash that leaves its unit standing adds the attacker's riders.
                cleave_value += AI_REPLY.cleave_share
                    * riders_price(
                        state,
                        &neighbour,
                        splash.dealt,
                        splash.rider_burn,
                        splash.rider_toxic,
                        prices,
                    );
            }
        }
    }

    // R1124, R4065001: what a blow that exiles removes is the whole unit, with no Death left behind and no
    // Reborn body back (`unit_worth`), where a kill removes `kill_worth`.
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
    // R4064001: a blow that converts is worth the counter it adds, a strike back that does costs the
    // attacker its own, unless the attacker destroys the target first.
    if lands && let Some(kind) = a.converts {
        value += counter_price(state, target, kind, out.converted, prices);
    }
    // R5229000, §4.4 step 7: a blow that leaves its unit standing adds its striker's riders, the target's
    // and the strike back's alike (`fight` empties a blow that never lands).
    value += riders_price(state, target, out.dealt, out.rider_burn, out.rider_toxic, prices);
    if dies {
        value -= removed(&t, attacker);
    }
    if let Some(kind) = t.converts
        && !(a.first_strike && !t.first_strike && kills)
    {
        value -= counter_price(state, attacker, kind, back.converted, prices);
    }
    value -= riders_price(
        state,
        attacker,
        back.dealt,
        back.rider_burn,
        back.rider_toxic,
        prices,
    );
    // §4.4 step 9: what the attack's hits deal beyond each unit's health goes on to the target's hero
    // through its Armor and caps (`projected_damage`: a Cleave's hits too, R176, and nothing when a
    // First Strike defender destroys the attacker first).
    let trampled = if trample {
        subsystems::projected_damage(
            state,
            attacker,
            &AttackTarget::Unit {
                instance: target.clone(),
            },
        )
    } else {
        0
    };
    if trampled > 0 {
        value += reply_face_value(state, target.controller, trampled);
    }
    // §4.4 step 8: Lifesteal heals the attacker's hero by what each of its hits deals, which step 5 does
    // not cap at the unit's health but for a Trample hit, whose rest heals as it lands on the hero.
    if lands && has_keyword(&a.view.keywords, KeywordKind::Lifesteal) {
        let amount = on_unit(out.dealt, &t) + splashed + trampled;
        value += lifesteal_value(state, attacker.controller, amount);
    }
    Trade {
        value: value + cleave_value,
        kills,
        splash_kills,
    }
}

/// Static trader's value of `damage` to `seat`'s hero: `AI_EVAL.win` if lethal against `effective_life`
/// (pool in Duos, R964000; never if cannot lose, R2201000), else `AI_REPLY.face_per_damage` per point.
pub fn reply_face_value(state: &GameState, seat: PlayerId, damage: i32) -> f64 {
    if jackioh_engine::can_lose(state, seat) && damage >= effective_life(state, seat) {
        AI_EVAL.win
    } else {
        AI_REPLY.face_per_damage * f64::from(damage)
    }
}

/// R5310000, §4.4 step 2: what the Armor wear of a hit of `attack` on `defender`'s hero is worth: `w.hero_armor`,
/// the evaluation's price of a point of a hero's Armor, at `AI_REPLY.face_per_damage`, for each point the hit
/// wears (R5183000), a hit the Armor takes whole included, read through `subsystems::projected_hero_damage_worn`
/// from a count of 0. 0 without `w.armor_wear_read`, for a Pierce hit (R346), on Armor that is only an aura's or
/// a modifier's, and on a hero immune to damage.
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

/// The static trader's value of `attacker` hitting `defender`'s hero: `AI_EVAL.win` when
/// `face_is_lethal`, else `reply_face_value` of what the hit deals through the hero's Armor and caps
/// (`projected_hero_damage`), and with `AI_EVAL.pool_and_conversion_read` its side's damage pools
/// (R4064000); a hit that Burns or is Toxic instead is worth `face_per_damage` of `hero_affliction` of
/// the life its counter's ticks add (R4064001). With `AI_EVAL.damage_rider_read` too, a hit that leaves
/// the hero life adds the life its source's riders' ticks take (`hero_ticks_added_by`, §4.4 step 7,
/// R5229000). With `AI_EVAL.armor_wear_read`, a hit that leaves the hero life adds the Armor of the hero's
/// own it wears (`armor_wear_value`, R5310000), so a hit the Armor takes whole is worth more than nothing,
/// a converting hit's wear aside. A Lifesteal attacker's hit that is not lethal adds the heal of what it deals
/// (`lifesteal_value`, the term `trade_value` adds for a hit on a unit, #3858).
/// The reply's ranking and the seat's own move order (`candidates.rs`, #2825) read it alike.
pub(crate) fn face_value(
    state: &GameState,
    attacker: &CardInstance,
    defender: PlayerId,
    face_is_lethal: bool,
) -> f64 {
    if face_is_lethal {
        return AI_EVAL.win;
    }
    let view = unit_view(state, attacker);
    let pierce = pierces(state, Some(attacker), None);
    let read = AI_EVAL.pool_and_conversion_read;
    // R4064001: a converting hit deals the hero nothing; it is worth the life its counter's ticks add.
    if read && let Some(kind) = converts_to(state, attacker) {
        let struck = subsystems::projected_hero_damage(state, defender, view.attack, pierce);
        return AI_REPLY.face_per_damage
            * AI_EVAL.hero_affliction
            * f64::from(hero_ticks_added(state, defender, kind, struck, &AI_EVAL));
    }
    // R4064000: the hit meets what the hero's side's damage pools have left (`projected_damage`, R4032000).
    let damage = if read {
        subsystems::projected_damage(state, attacker, &AttackTarget::Hero { player: defender })
    } else {
        subsystems::projected_hero_damage(state, defender, view.attack, pierce)
    };
    let mut hit = reply_face_value(state, defender, damage);
    // A lethal hit is the win, whatever it heals or adds.
    if hit >= AI_EVAL.win {
        return hit;
    }
    // R5310000, §4.4 step 2: a hit that leaves the hero life also wears the Armor of its own it meets, a hit
    // the Armor takes whole included (R5183000).
    hit += armor_wear_value(state, defender, view.attack, pierce, &AI_EVAL);
    // R5229000, §4.4 step 7: a hit that leaves the hero life adds its source's riders, worth the life
    // their ticks take, as a converted hit's counter is.
    if read && AI_EVAL.damage_rider_read && damage < effective_life(state, defender) {
        let (burn, toxic) = riders_of(state, attacker).after(damage);
        if burn > 0 || toxic > 0 {
            hit += AI_REPLY.face_per_damage
                * AI_EVAL.hero_affliction
                * f64::from(hero_ticks_added_by(state, defender, burn, toxic, &AI_EVAL));
        }
    }
    // §4.4 step 8: Lifesteal heals the attacker's hero by what the hit deals, on a hero as on a unit
    // (#3858).
    if !has_keyword(&view.keywords, KeywordKind::Lifesteal) {
        return hit;
    }
    hit + lifesteal_value(state, attacker.controller, damage)
}

/// Ranked attacks worth making from `legal`. When `face_is_lethal`, every hero attack is `AI_EVAL.win` (#1634).
fn ranked_attacks(
    state: &GameState,
    seat: PlayerId,
    legal: &[ActionBody],
    face_is_lethal: bool,
    prices: &Prices,
) -> Vec<ActionBody> {
    // The attacker's own read of each hit (`front_value`): anything else, and a hit worth nothing, is left out.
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

/// Reduces one opponent action, counting its surcharges (#1429): `None` when the counter cannot pay
/// them, which cuts the reply as a spent counter does (R4809000); else the state reached, or the
/// refusal or caught panic as `Err`.
fn reduce_for(
    state: &GameState,
    actor: PlayerId,
    action: &ActionBody,
    counter: &dyn NodeCounter,
) -> Option<SimStep> {
    // R4809000: a surcharge the counter cannot pay cuts the reply here rather than drain it node by
    // node; skipped, the step would read as the opponent passing it up.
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
            Some(Ok(next.state))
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

/// R3696001: whether a play of `instance_id` guesses a secret of `seat`'s it may not read: the card's
/// link names a secret `seat` owns that is not revealed (R862, R860).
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

/// Step 1: best play of a known hand card not in `hidden` if beating standing still. R3696001: a card
/// guessing an unrevealed secret of the seat's is tried with one guess (`one_guess_per_card`), and while
/// a known card would be discarded at the end of `opp`'s turn (`doomed_known_card`), every play and
/// standing still are compared after that end. R5679002: a play that ranks every shipped card as it
/// resolves (`ranks_every_card`, the §10.7 scorer) is held back as a hidden card's is: its trial plays,
/// one or more for each card it ranks, cost thousands of ordinary steps, past a whole decision's budget,
/// where its `expensive_def_nodes` charges a hundred.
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

/// `opp`'s own evaluation of `state`, or with `at_close` of the position once it ends its turn there
/// (R3696001), `state`'s own when the end of turn is refused. `None` when the counter refused a node.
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

/// The best of `tries` for `opp` by its own evaluation: one that wins the game at once, else the one
/// whose result beats standing still by the most (ties keep the list's order). With `at_close`, each
/// try and standing still are judged after `opp` ends its turn there (`judged`, R3696001).
/// `Known::Cut` when the counter refused a node, or when a try's surcharge does not fit it (R4809000).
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

/// `best_try`, and with `answer_own` (R5678000) a try that leaves `opp`'s own prompt open is judged once
/// that prompt is answered by its best answer (`best_auto_answer`, one node an answer tried): the
/// Discover an Activate opens is the use's worth, which the open prompt alone never shows.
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
        // R4809000: a try whose surcharge the counter cannot pay past the node `simulate` takes cuts
        // the reply: `simulate` would refuse it as a refused step, and the reply would play on as if
        // the opponent held the play back.
        let surcharge = surcharge_nodes(state, opp, action);
        if surcharge > 0 && counter.used() + 1 + surcharge > counter.limit() {
            return Known::Cut;
        }
        let next = match simulate(state, opp, action, counter, prices) {
            None => return Known::Cut,
            Some(Err(_)) => continue,
            Some(Ok(next)) => next,
        };
        let own_prompt = next
            .pending
            .as_ref()
            .is_some_and(|pending| pending.player_id == opp);
        let next = if answer_own && own_prompt {
            match best_auto_answer(&next, opp, AnswersTried::Drawn, counter, "probe", prices) {
                None => return Known::Cut,
                Some(Err(_)) => continue,
                Some(Ok(answered)) => answered,
            }
        } else {
            next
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

/// Where a visible activation is aimed, in the order a reply step tries them.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Aim {
    /// At the seat's hero, where a lethal one is.
    SeatHero,
    /// At a card the seat controls: the opponent's activated removal.
    SeatCard,
    /// Anything else, an activation with no target among them.
    Other,
}

/// The targets `action` carries.
fn targets_of(action: &ActionBody) -> &[Selection] {
    match action {
        ActionBody::Activate { targets, .. } | ActionBody::ActivatePower { targets, .. } => {
            targets.as_deref().unwrap_or(&[])
        }
        _ => &[],
    }
}

/// Where `action` aims, read off the targets it carries.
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

/// R4515000: the pick `action` makes (its source, ability, modes and targets), without the Tribute set
/// that pays for it.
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

/// R4515000: the highest of `worths` (each of the seat's Units' `unit_worth`) among the cards `action`
/// targets; `f64::NEG_INFINITY` when it targets none of them (another card of the seat's), so it ranks
/// last.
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

/// The order a reply step tries `tries` (the visible activations, in `legal_actions` order) in, before
/// the cut. `legal_actions` lists the activating side's own targets first and each source's targets
/// lane by lane, so a cut of that order would leave the seat's hero, its fifth lane and a second source
/// or ability out of reach. R4515000:
/// 1. every try aimed at the seat's hero, in legal order, each of its Tribute sets included;
/// 2. then the tries aimed at a card of the seat's, one per pick (`pick_of`), dealt round-robin over
///    each source and ability (`source_of`) in legal order: each one's best target, then each one's
///    second, and so on, its targets ranked by `aimed_worth`, the seat's `unit_worth` of the Unit aimed
///    at, highest first (ties, and the seat's other cards after its Units, keep legal order);
/// 3. then the later Tribute sets of those picks, in legal order;
/// 4. then every other try, in legal order.
///
/// It reads only the tries' targets and the seat's own Units (R185).
fn ordered_tries(
    state: &GameState,
    seat: PlayerId,
    tries: Vec<ActionBody>,
    prices: &Prices,
) -> Vec<ActionBody> {
    // Built at the first try aimed at a card of the seat's, so a step with none reads no unit.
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
        // Highest worth first; `sort_by` is stable, so equal worths keep legal_actions order.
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

/// Step 2's tries: `legal`'s activations whose source the seat can see (`visible_source`), in
/// `ordered_tries`' order, cut to AI_REPLY.visible_activations.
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

/// R5678000: `visible_activation` as the root's activation probes try a card's uses
/// (`evaluate::price_uses`), a use that opens its user's own prompt (a Discover, S++ #13 Precision Miner
/// mk4) judged once that prompt is answered by its best answer (`best_try_answering`).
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

/// Step 3, R49: the opponent's Deft units in Defense Position may switch to Attack and still attack.
/// Each one whose switch `legal` lists and whose attack is unspent (`deft_ready_switch`), in
/// legal_actions order, is switched on trial, one node; the first whose best-ranked attack after the
/// switch is one of its own keeps the switch. Otherwise every such unit stays in Defense.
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
        // The trial ranks as before #1634: one hit at a time.
        let best = ranked_attacks(&switched, seat, &after, false, prices)
            .into_iter()
            .next();
        if matches!(&best, Some(ActionBody::Attack { attacker_id, .. }) if attacker_id == instance_id) {
            return Known::Played(Box::new(switched));
        }
    }
    Known::Nothing
}

/// Step 4 (#1696): once no attack is worth making, trials the switches `defense_switch_tries` lists,
/// one node each, and keeps the best by the opponent's own evaluation when it beats standing still
/// (`best_try`): to Defense of units in Attack (§4.1, R49), and back to Attack of units in Defense
/// without Deft (R4433000), a switch that spends the unit's exertion, so it attacks from its next turn.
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

/// Step 4's tries, in `legal` order: the switches to Defense Position of the opponent's units in Attack,
/// up to `defense_cap`, then the switches back to Attack of its units in Defense without Deft, up to
/// `attack_cap` (R4433000). A Deft unit in Defense is step 3's (`deft_switch`, R49), whose Defense
/// already counts its whole attack. `legal` lists no switch a unit has spent (§4.1), so none flips twice.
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

/// Step 4, R4187000: facing lethal, the switches to Defense Position that lower the seat's threat
/// (`wall_switches`, R2976000), up to `AI_REPLY.defense_switches`, tried with `attack`, the best-ranked
/// attack, first, one node each; the best by the opponent's own evaluation is kept (`best_try`), so a
/// winning attack still goes first and a wall only when it beats both that attack and standing still.
/// Nothing while the opponent's attacks left reach the seat's face together (`ready_gap`), nor for a Deft
/// unit that may still attack, which keeps its switch for after its attack (R49).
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

/// The ids of the cards the opponent holds unseen: its hand and its library, as sampled.
pub fn hidden_card_ids(state: &GameState, seat: PlayerId) -> IndexSet<String> {
    let side = &state.players[seat.opponent()];
    side.hand
        .iter()
        .chain(side.library.iter())
        .map(|card| card.id.clone())
        .collect()
}

/// Simulates the opponent's reply turn according to the reply rules until the seat's next main phase
/// or prompt, or game end; a turn whose `AI_REPLY.max_steps` run out is ended there (R4810000). Prompts
/// get `best_auto_answer`. Returns `None` when the node counter exhausts, or cannot pay a step's
/// surcharge (R4809000).
pub fn simulate_reply(
    state: &GameState,
    seat: PlayerId,
    counter: &dyn NodeCounter,
    hidden: &IndexSet<String>,
    prices: &Prices,
) -> Option<GameState> {
    let opp = seat.opponent();
    let mut current = state.clone();
    // R4810000: the known plays and visible Activates made so far, held to `AI_REPLY.play_steps`.
    let mut plays = 0;
    for taken in 0..AI_REPLY.max_steps + AI_REPLY.close_steps {
        if current.result.is_some() {
            return Some(current);
        }
        if let Some(pending) = &current.pending {
            // The seat's own prompt at its next turn start is where its next decision begins.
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
        // R4810000: the turn's steps ran out with the opponent still on turn: it ends its turn, so the
        // line is scored at the seat's next decision as every other reply is. A refused endTurn ends
        // the reply where it stands.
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

        // One legal_actions serves the known-play try (its ordered candidates), the visible
        // activations, the Deft switches, the static trader's attack list and the position switches.
        let legal = legal_actions(&current, opp);
        // R4810000: past `AI_REPLY.play_steps` known plays and Activates a step tries neither, so the
        // attacks keep the rest of the turn's steps.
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

        // #1634, R5027000: one board read per step: do the attacks left reach the face together? Then
        // every hit on the hero is the win, so the face goes first.
        let face_is_lethal = ready_gap(&current, opp) <= 0.0;
        let attack = ranked_attacks(&current, seat, &legal, face_is_lethal, prices)
            .into_iter()
            .next();
        // #1696: no attack is worth making, so before it ends its turn the opponent switches a unit
        // its evaluation would rather have in Defense Position, or (R4433000) one without Deft it would
        // rather have back in Attack.
        // R4187000: facing lethal, it weighs a wall against that attack.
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
        // An attack the engine refused ends the turn instead; a refused endTurn ends the reply where it
        // stands.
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

/// Scores a closed line after opponent's reply, evaluated at next decision (`coming_mana`, #1995).
/// `None` when the counter ran out.
pub fn reply_score(
    end: &GameState,
    seat: PlayerId,
    root_turn: i32,
    counter: &dyn NodeCounter,
    hidden: &IndexSet<String>,
    prices: &Prices,
) -> Option<f64> {
    let status = line_status(end, seat, root_turn);
    // A line that ended the game, or stopped on the seat's own prompt, keeps its static score, the
    // hand eval's.
    if matches!(status, LineStatus::Over | LineStatus::Open) {
        return Some(evaluate_priced(end, seat, NextSwing::Enemy, &AI_EVAL, prices));
    }
    let unspent = if status == LineStatus::Passed {
        end.players[seat].turn_log.unspent_at_end.unwrap_or(0)
    } else {
        0
    };
    let after = simulate_reply(end, seat, counter, hidden, prices)?;
    let first = replied_score(end, &after, seat, unspent, prices);
    // #1995: a countdown still waiting at the seat's next decision is scored a second time, fired.
    let Some((fired, wait)) = countdowns_due(end, &after, seat) else {
        return Some(first);
    };
    let refired = simulate_reply(&fired, seat, counter, hidden, prices)?;
    let second = replied_score(end, &refired, seat, unspent, prices);
    let share = (0..wait).fold(1.0, |share, _| share * AI_REPLY.countdown_share);
    Some(first + share * (second - first))
}

/// A passed line's score at `after`, where the reply from `end` stopped: the hand eval
/// with whoever swings next, less the crystals the line left `unspent`, plus what that Float brought
/// its Float-discount cards at `end` (R3695000).
fn replied_score(end: &GameState, after: &GameState, seat: PlayerId, unspent: i32, prices: &Prices) -> f64 {
    let next = if after.active == seat {
        NextSwing::Seat
    } else {
        NextSwing::Enemy
    };
    // R844, §2.3: the coming refreshes count as the line's end priced them (`coming_mana`): what the
    // reply's refreshes spent (lost, or moved by a rider) still counts, and what the reply set does not.
    let spent = if after.result.is_none() {
        coming_mana(end, seat, &AI_EVAL) - coming_mana(after, seat, &AI_EVAL)
    } else {
        0.0
    };
    evaluate_priced(after, seat, next, &AI_EVAL, prices) + spent - AI_EVAL.unspent_mana * f64::from(unspent)
        + float_credit(end, seat, unspent, &AI_EVAL)
}

/// #1995: advances countdowns waiting at `after` (public badges, R1181000, R169, R185) to seat's
/// next turn start; calculates wait turns for `AI_REPLY.countdown_share`. `None` when none waits.
fn countdowns_due(end: &GameState, after: &GameState, seat: PlayerId) -> Option<(GameState, i32)> {
    if !after.delayed.iter().any(has_countdown) {
        return None;
    }
    let mut fired = end.clone();
    let mut wait: Option<i32> = None;
    for entry in fired.delayed.iter_mut().filter(|entry| has_countdown(entry)) {
        let Some(due) = after
            .delayed
            .iter()
            .find(|waiting| waiting.id == entry.id)
            .and_then(|waiting| waiting.due_own_turn)
        else {
            continue;
        };
        let past_next = (due - after.players[entry.at.player].turns_started - 1).max(0);
        wait = Some(wait.map_or(past_next, |farthest| farthest.max(past_next)));
        entry.at = DelayedAt {
            phase: Phase::Start,
            player: seat,
        };
        entry.due_own_turn = Some(end.players[seat].turns_started + 1);
        entry.not_before = None;
    }
    wait.map(|wait| (fired, wait))
}

#[cfg(test)]
mod tests {
    use jackioh_engine::config::HERO_HEALTH;
    use jackioh_engine::testkit::{Keyword, Scenario, Value, json, scenario};
    use jackioh_engine::{ModifierExpiry, ModifierKind, PlayerModifier};

    use super::*;
    use crate::config::GREEDY_EVAL;
    use crate::simulate::create_node_counter;

    /// C+ #13 Mommy Barker, whose Radiant face is a 4/2 Reborn.
    const BARKER: &str = "classicplus-013";
    /// #77 Professor Curvature, whose Radiant face is a vanilla 6/6.
    const CURVATURE: &str = "core-077";
    /// #8 Mr. Vanilla, a vanilla 4/4.
    const VANILLA: &str = "core-008";
    /// #67 Zoomerbin Oomen, a 1/2.
    const OOMEN: &str = "core-067";
    /// #20 Pointmaster, a 6/1 Rush, First Strike (Radiant 12/2, Divine Shield too).
    const POINTMASTER: &str = "core-020";
    /// M+ #7 Life Mage, whose Radiant face makes healing its controller's hero twice as effective
    /// (R1180003).
    const LIFE_MAGE: &str = "meditativeplus-007";
    /// C+ #22 Blood Moon, whose Radiant face is a face-up Field Trap converting enemy heals.
    const MOON: &str = "classicplus-022";
    /// M #22 Mind Games: a choice kept secret, its reward at the caster's next turn start, a Fortify
    /// Mind handed to the other side.
    const MIND_GAMES: &str = "meditative-022";
    /// M #22.1 Fortify Mind: Temporary, a guess at the Mind Games; discarded, all three penalties.
    const FORTIFY: &str = "meditative-022-1";
    /// #5 Stockpile, left in p1's hand so that its turn does not end by itself after the cast.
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

    /// The worth of Mommy Barker's Reborn body (§4.5 step 4): its Radiant 4/2 at 1 health, no Reborn.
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

    /// What healing a 1v1 hero at `life` by `amount` is worth on `hero_value`'s curve.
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

    /// R4792000: p2's ready Mayor facing p1 at 5 health with no unit. `legal_actions` lists its attack
    /// with the target the engine draws, which can only be p1's hero: the static trader takes it, so the
    /// reply ends the game, where it used to price the attack at nothing and end its turn.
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
        // §4.4 step 4: the Oomen takes no damage, so there is no step 5 and no excess for step 9.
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
        // §4.3 step 1: the Pointmaster's 6 destroys the Vanilla before it strikes, so its blow deals
        // nothing, chips nothing and heals nothing (R4171000).
        assert!(!trade.kills);
        let expected = -kill_worth(s.state(), s.card(VANILLA), &AI_EVAL, Prices::NONE);
        assert!((trade.value - expected).abs() < 1e-9, "{}", trade.value);
    }

    /// R4171000: an attacker without First Strike that a First Strike defender destroys first lands no
    /// blow, so the static trader prices the attack as the attacker lost and nothing else: no chip on a
    /// plain Pointmaster's 1 health, no pop of a Radiant one's Divine Shield.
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

    /// R5310000: a 4-attack hit that Armor 4 takes whole wears 1 off it, worth `wear` and less than a point of
    /// damage; through Armor 3 it deals 1 and wears 1; on a hero with no Armor it is worth its 4 as before.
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

    /// R5310000: a Pierce hit meets no Armor and wears none (R346); Going Long's aura of Armor 2 never wears;
    /// a hero immune to damage wears nothing. Each is worth what it was before.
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

    /// R5310000: the wear is priced under `armor_wear_read`, on in `AI_EVAL` and off in `GREEDY_EVAL`, and a
    /// Pierce hit wears nothing.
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

    /// R5310000: p2's Mr. Vanilla facing p1's hero behind Armor 4 of its own: its hit, which the Armor takes
    /// whole, is worth the wear alone, so the reply keeps it, where it ranked nothing (with the flag off the
    /// wear is 0, the worth `ranked_attacks` drops).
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

    /// p2's reply attacks at `health`, best first: its Lifesteal Mr. Vanilla and its Radiant Professor
    /// Curvature, a 6/6, facing p1's Zoomerbin Oomen.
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

    /// `s`'s attack of `attacker` on `target_id`.
    fn attack_of(s: &Scenario, attacker: &str, target_id: &str) -> ActionBody {
        ActionBody::Attack {
            attacker_id: s.card(attacker).id.clone(),
            target_id: target_id.to_owned(),
        }
    }

    #[test]
    fn at_low_life_both_lifesteal_hits_outrank_a_plain_face_hit() {
        // At 3 life the heal of 4 is worth about 5.00 wherever the Vanilla hits: on the hero 4 + 5.00,
        // on the Oomen its kill's 3.20 + 5.00, both above the Curvature's 6 on the face (#1820, #3858).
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

    /// p2's turn after p1 cast Mind Games keeping `kept` secret and ended its turn, the Fortify Mind it
    /// handed p2 in p2's hand; with the ids p2 held unseen before the cast (`hidden`, so the Fortify
    /// Mind, which the AI watched arrive, is known).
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

    /// Before R3696001 the reply compared each guess with the position now, where no guess pays, and
    /// kept the card into cleanup's three penalties; judged after its turn ends, it plays it.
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

    /// The one guess tried is drawn before anything is weighed, so it is the same whichever choice
    /// the AI kept: it wins against exactly one of them (R864), and only there is the reward gone.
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

    /// A revealed secret is no guess, so every play of the card is tried; and the guess is the
    /// world's: other seeds draw other guesses.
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

    /// R4433000: with `attack_switches` at 0, step 4 tries exactly the switches to Defense it tried
    /// before (#1696's filter, kept here as it read); on, the switch back of the Greaser in Defense comes
    /// after them, and the Deft Duelist's, though legal, is never among them (step 3's, R49).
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
    /// C #21 Turtinator: "Activate: Tribute another Unit. Deal damage equal to its Attack" to a Unit or
    /// hero.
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

    /// R4515000: two Cannons facing four 3/6s and a Greaser in lane 5. Before it, the four tries were
    /// the first Cannon's at lanes 1 to 4; now each Cannon's is at the Greaser first, then each one's at
    /// lane 1 (equal worths keep legal order).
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

    /// R4515000: Turtinator, with two Units to tribute, hits the seat's hero once per Tribute set, and
    /// both hits come first; its hits on the seat's Units follow once each, the Greaser's first, paid by
    /// the first set, and the same hits paid by the second set wait behind them.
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
    /// and the reply destroys the lane-5 Greaser. (A
    /// Cannon mk4 until issue #4783 took its damage to 6, which leaves a 7/7 standing.)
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

    /// R4515000, R185: the tries read only the visible sources and the seat's own Units, so a hand card
    /// of the opponent's the seat cannot see changes none of them.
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
}
