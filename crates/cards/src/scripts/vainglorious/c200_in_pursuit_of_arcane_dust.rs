//! SPEC §8.16 VG #200 In Pursuit of Arcane Dust (R5865100, R7758000, R7783005, R7783006, R7760020, R1854000,
//! R8566013, R8566014).
//! Aura: the leftmost hand card has Disenchant; a Disenchant from that slot runs the line for the card's
//! printed type (R7783005). Quest: Disenchants, printed counts; reward: a once-a-turn Activate taking the
//! opponent's leftmost hand card (R7783006). Since #8566 (R8566014): capped a turn, Unit tokens
//! too (R8566013), and the reward runs the taken card's line. `script_before_balance_vg_ii` keeps
//! the card before (R767000).
//! R9023000: this turn's Disenchants of its cap show on the field.

use jackioh_engine::effects::{
    AddToHandArgs, RememberArgs, TuneArgs, add_to_hand, cast_random, discard_random, remember, set_radiant,
    summon, upgrade,
};
use jackioh_engine::prelude::*;
use jackioh_engine::query::zone_cards;
use jackioh_engine::zones::OffFieldZone;

pub const ID: &str = "vainglorious-200";

const RUSH_TOKEN: &str = "core-t-rush";
const COIN: &str = "core-t-coin";
/// "Quest: Disenchant 12 cards" (Radiant 8), printed: a quest goal reads no tuning.
const DISENCHANTS: i32 = 12;
const RADIANT_DISENCHANTS: i32 = 8;
/// The quest's one stage.
const STAGE: u32 = 1;
/// Memory: the reward is the card's.
const REWARDED: &str = "rewarded";
/// R8566014: "at most 5 Disenchants a turn this way".
const MAX_DUSTS_A_TURN: i64 = 5;
/// Memory: this turn's Disenchants through its aura, `{ "turn": t, "count": n }` (R8566014).
const DUSTED: &str = "dusted";

/// R8566014: how many of its Disenchants `me` has run this turn.
fn dusted_this_turn(state: &GameState, me: &CardInstance) -> i64 {
    me.memory
        .get(DUSTED)
        .filter(|dusted| dusted.get("turn").and_then(Value::as_i64) == Some(i64::from(state.turn)))
        .and_then(|dusted| dusted.get("count"))
        .and_then(Value::as_i64)
        .unwrap_or(0)
}

fn stages(count: i32) -> Vec<QuestStage> {
    json_as(json!([{
        "name": "Arcane Dust",
        "goals": [{ "id": "dust", "text": format!("Disenchant {count} cards"),
                    "goal": { "kind": "disenchants", "count": count } }],
        "reward": { "id": "dust",
                    "text": "Gain \"Activate: Disenchant the leftmost card in your opponent's hand, for its effect.\"" },
    }]))
}

/// R7783005: the line for one printed type.
fn line(ctx: &mut EffectContext<'_>, card_type: CardType, radiant: bool) -> Vec<Effect> {
    match card_type {
        CardType::Spell => vec![cast_random(json_as(json!({
            "query": { "type": "Spell", "cost": param(&*ctx, "spellCost") },
            "count": 1,
        })))],
        CardType::Unit => vec![summon(json_as(json!({ "defId": RUSH_TOKEN, "radiant": radiant })))],
        CardType::Trap => vec![discard_random(json_as(json!({
            "count": param(&*ctx, "discards"),
            "player": "enemy",
        })))],
        CardType::FieldSpell => vec![add_to_hand(AddToHandArgs {
            def_id: Some(COIN.to_string()),
            radiant: radiant.then_some(true),
            ..AddToHandArgs::default()
        })],
        CardType::FieldTrap => {
            let plain: Vec<String> = zone_cards(ctx.state, ctx.controller, OffFieldZone::Hand)
                .iter()
                .filter(|card| !card.radiant)
                .map(|card| card.id.clone())
                .collect();
            let Some(picked) = ctx.rng.pick(&plain).cloned() else {
                return Vec::new();
            };
            let mut effects = vec![set_radiant(json_as(json!({ "instanceId": picked })))];
            if radiant {
                effects.push(upgrade(TuneArgs {
                    instance_id: Some(picked),
                    times: Some(param(&*ctx, "buffs")),
                    ..TuneArgs::default()
                }));
            }
            effects
        }
    }
}

/// `capped`: #8566's at most `MAX_DUSTS_A_TURN` a turn, each counted (R8566014).
fn dust(radiant: bool, capped: bool) -> TriggerDef {
    TriggerDef::new("vg-200-dust", &[GameEventType::Disenchanted], move |ctx, event| {
        let GameEvent::Disenchanted { def_id, .. } = event else {
            return Vec::new();
        };
        let card_type = def_of(Some(&*ctx.state), def_id).type_;
        let mut effects = Vec::new();
        if capped {
            let count = ctx.live_self().map_or(0, |me| dusted_this_turn(&*ctx.state, me)) + 1;
            effects.push(remember(RememberArgs {
                key: DUSTED.to_string(),
                value: json!({ "turn": ctx.state.turn, "count": count }),
            }));
        }
        effects.extend(line(ctx, card_type, radiant));
        effects
    })
    .with_when(move |ctx, event| {
        disenchanted_leftmost(event)
            && disenchanted_card(event).is_some_and(|(player, _)| player == ctx.controller)
            && (!capped || ctx.live_self().is_some_and(|me| dusted_this_turn(&*ctx.state, me) < MAX_DUSTS_A_TURN))
    })
}

/// R8566014: the reward runs the taken card's line for this card's controller.
fn take_and_dust(radiant: bool) -> Hook {
    hook(move |ctx| {
        let enemy = opponent_of(ctx.controller);
        let Some(card_type) = zone_cards(ctx.state, enemy, OffFieldZone::Hand)
            .first()
            .map(|card| def_of(Some(&*ctx.state), &card.def_id).type_)
        else {
            return Vec::new();
        };
        let mut effects = vec![send_leftmost_hand_card_to_graveyard(PlayerSpec::Enemy)];
        effects.extend(line(ctx, card_type, radiant));
        effects
    })
}

fn reward() -> TriggerDef {
    TriggerDef::new("vg-200-reward", &[GameEventType::QuestCompleted], |ctx, event| {
        match subsystems::completed_stage_of(ctx, event) {
            Some(STAGE) => vec![remember(RememberArgs {
                key: REWARDED.to_string(),
                value: json!(true),
            })],
            _ => Vec::new(),
        }
    })
}

/// `capped`: none once `MAX_DUSTS_A_TURN` ran this turn (R8566014).
fn leftmost_aura(capped: bool) -> AuraHook {
    aura_hook(move |args| {
        if capped && dusted_this_turn(args.state, args.self_) >= MAX_DUSTS_A_TURN {
            return Vec::new();
        }
        let controller = args.self_.controller;
        let Some(leftmost) = zone_cards(args.state, controller, OffFieldZone::Hand).first().map(|card| card.id.clone()) else {
            return Vec::new();
        };
        vec![AuraEntry {
            applies: Box::new(move |card: &CardInstance| card.id == leftmost),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Disenchant]),
                ..StatMod::default()
            },
        }]
    })
}

fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let dusted = dusted_this_turn(ctx.state, ctx.self_);
        vec![PreviewValue {
            display: Some(format!("{dusted}/{MAX_DUSTS_A_TURN}")),
            ..count_preview("up to 5 times a turn", i32::try_from(dusted).unwrap_or(i32::MAX))
        }]
    })
}

/// `balance_vg_ii`: #8566's face (R8566013, R8566014).
fn face(radiant: bool, balance_vg_ii: bool) -> Script {
    Script {
        static_flags: balance_vg_ii.then(|| StaticFlags {
            disenchants_unit_tokens: Some(true),
            ..StaticFlags::default()
        }),
        preview: balance_vg_ii.then(preview),
        aura: Some(leftmost_aura(balance_vg_ii)),
        stages: stages(if radiant { RADIANT_DISENCHANTS } else { DISENCHANTS }),
        triggers: vec![dust(radiant, balance_vg_ii), reward()],
        activations: vec![ActivationDecl {
            id: "dust".to_string(),
            label: "Disenchant the leftmost card in your opponent's hand".to_string(),
            uses: ActivationUses::Count(1),
            cost: None,
            targets: Vec::new(),
            modes: Vec::new(),
            can_activate: None,
            has: Some(Arc::new(|args: HookArgs<'_>| {
                args.self_.memory.get(REWARDED) == Some(&Value::Bool(true))
            })),
            run: if balance_vg_ii {
                take_and_dust(radiant)
            } else {
                hook(|_ctx| vec![send_leftmost_hand_card_to_graveyard(PlayerSpec::Enemy)])
            },
        }],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, true),
        radiant: face(true, true),
    }
}

/// Before #8566, kept for replays (R767000).
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::{DISENCHANTS, ID, RADIANT_DISENCHANTS, script_before_balance_vg_ii};

    const MAX_DUSTS_A_TURN: i32 = super::MAX_DUSTS_A_TURN as i32;
    use crate::testing::*;

    const SPELL: &str = HIT_JOB;
    const UNIT: &str = "stand-in (1) 1/1";
    const TRAP: &str = "stand-in (1) Trap";
    const FIELD_SPELL: &str = "stand-in (1) Field Spell";
    const FIELD_TRAP: &str = "stand-in (1) Field Trap";
    const RUSH: &str = "core-t-rush";
    const COIN: &str = "core-t-coin";

    fn dusting(radiant: bool, hand: Value, p2_hand: usize) -> Scenario {
        let mut s = scenario(json!({
            "seed": "vg-200",
            "p1": { "backrow": [card_spec(ID, radiant)], "hand": hand, "library": filler(6), "mana": 1 },
            "p2": { "hand": filler(p2_hand), "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn leftmost(s: &Scenario) -> String {
        s.hand(P1)[0].id.clone()
    }

    fn disenchantable(s: &Scenario) -> Vec<String> {
        legal_actions(s.state(), P1)
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::Disenchant { instance_id } => Some(instance_id),
                _ => None,
            })
            .collect()
    }

    fn dust_leftmost(s: &mut Scenario) {
        let id = leftmost(s);
        s.disenchant(id.as_str());
    }

    fn next_turn(s: &mut Scenario) {
        s.end_turn();
        s.end_turn();
        assert_eq!(s.state().active, P1);
    }

    fn rewarded(radiant: bool, count: i32) {
        let hand: Vec<Value> = (0..count).map(|_| json!(FIELD_SPELL)).collect();
        let mut s = scenario(json!({
            "seed": "vg-200-reward",
            "p1": { "backrow": [card_spec(ID, radiant)], "hand": hand, "library": filler(6), "mana": 1 },
            "p2": { "hand": [FIELD_SPELL, FILLER, FILLER], "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        for done in 0..count - 1 {
            if done > 0 && done % MAX_DUSTS_A_TURN == 0 {
                next_turn(&mut s);
            }
            dust_leftmost(&mut s);
        }
        if (count - 1) % MAX_DUSTS_A_TURN == 0 {
            next_turn(&mut s);
        }
        assert!(s.activations_of(ID).is_empty(), "no reward before the last");
        dust_leftmost(&mut s);
        assert!(!s.activations_of(ID).is_empty(), "the reward's Activate");
        let target = s.hand(P2)[0].id.clone();
        let held = s.hand(P2).len();
        s.state_mut().players.p1.hand.retain(|card| card.def_id != COIN);
        let coins = |s: &Scenario| s.hand(P1).iter().filter(|card| card.def_id == COIN).count();
        let before = coins(&s);
        s.activate(ID, json!({}));
        s.expect_in_zone(target.as_str(), "graveyard");
        assert_eq!(s.hand(P2).len(), held - 1);
        assert_eq!(coins(&s), before + 1, "R8566014: the Field Spell it took adds The Coin");
    }

    /// R7783005: the type and printed Cost of the first card that resolved, the random cast.
    fn first_cast(s: &Scenario) -> (CardType, i32) {
        let def_id = s
            .events()
            .iter()
            .find_map(|event| match event {
                GameEvent::CardResolved { def_id, .. } => Some(def_id.clone()),
                _ => None,
            })
            .expect("a cast resolved");
        let def = card_def(&def_id);
        (def.type_, jackioh_engine::query_cost(&def))
    }

    #[test]
    fn r7783005_only_the_leftmost_card_has_disenchant() {
        let s = dusting(false, json!([FILLER, FILLER, FILLER]), 1);
        assert_eq!(disenchantable(&s), vec![leftmost(&s)]);
    }

    #[test]
    fn r8566014_at_most_five_disenchants_a_turn_then_none_until_the_next() {
        let hand: Vec<Value> = (0..7).map(|_| json!(FIELD_SPELL)).collect();
        let mut s = dusting(false, json!(hand), 1);
        for _ in 0..MAX_DUSTS_A_TURN {
            assert_eq!(disenchantable(&s).len(), 1);
            dust_leftmost(&mut s);
        }
        assert!(disenchantable(&s).is_empty(), "the sixth waits for the next turn");
        next_turn(&mut s);
        assert_eq!(disenchantable(&s), vec![leftmost(&s)]);
    }

    #[test]
    fn r8566013_a_unit_token_counts_as_a_unit_and_can_be_disenchanted() {
        let mut s = dusting(false, json!([RUSH, FILLER]), 1);
        let token = leftmost(&s);
        assert_eq!(disenchantable(&s), vec![token.clone()]);
        dust_leftmost(&mut s);
        let summoned = s.unit_at(P1, 1);
        assert_eq!(summoned.def_id, RUSH, "the Unit line");
        assert_ne!(summoned.id, token, "a new Rush Token; the one Disenchanted ceased (R11)");
    }

    #[test]
    fn r7783006_the_script_kept_from_before_balance_vg_ii_has_no_cap_and_refuses_a_unit_token() {
        crate::under_kept(ID, script_before_balance_vg_ii(), || {
            let hand: Vec<Value> = (0..7).map(|_| json!(FIELD_SPELL)).collect();
            let mut s = dusting(false, json!(hand), 1);
            for _ in 0..=MAX_DUSTS_A_TURN {
                dust_leftmost(&mut s);
            }
            let s = dusting(false, json!([RUSH, FILLER]), 1);
            let token = leftmost(&s);
            assert!(jackioh_engine::why_disenchant_refused(s.state(), P1, &token).is_err());
        });
    }

    mod base {
        use super::*;

        #[test]
        fn r7783005_a_unit_summons_a_rush_token() {
            let mut s = dusting(false, json!([UNIT, FILLER]), 1);
            dust_leftmost(&mut s);
            let token = s.unit_at(P1, 1);
            assert_eq!((token.def_id.as_str(), token.radiant), (RUSH, false));
        }

        #[test]
        fn r7783005_a_spell_casts_a_random_1_cost_spell() {
            let mut s = dusting(false, json!([SPELL, FILLER]), 1);
            dust_leftmost(&mut s);
            assert!(
                s.events().iter().any(|event| matches!(event, GameEvent::CardResolved { .. })),
                "a cast resolved"
            );
            assert_eq!(first_cast(&s), (CardType::Spell, 1), "a (1) Cost Spell");
        }

        #[test]
        fn r7783005_a_trap_makes_the_opponent_discard_one() {
            let mut s = dusting(false, json!([TRAP, FILLER]), 3);
            dust_leftmost(&mut s);
            assert_eq!(s.hand(P2).len(), 2);
        }

        #[test]
        fn r7783005_a_field_spell_adds_the_coin() {
            let mut s = dusting(false, json!([FIELD_SPELL, FILLER]), 1);
            dust_leftmost(&mut s);
            let coins: Vec<bool> = s.hand(P1).iter().filter(|card| card.def_id == COIN).map(|card| card.radiant).collect();
            assert_eq!(coins, vec![false]);
        }

        #[test]
        fn r7783005_a_field_trap_makes_a_random_hand_card_radiant() {
            let mut s = dusting(false, json!([FIELD_TRAP, FILLER]), 1);
            dust_leftmost(&mut s);
            assert!(s.hand(P1).iter().all(|card| card.radiant), "the one card left is Radiant");
        }

        #[test]
        fn r7783006_twelve_disenchants_give_the_activate_which_takes_the_opponents_leftmost_card() {
            rewarded(false, DISENCHANTS);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7783005_a_unit_summons_a_radiant_rush_token() {
            let mut s = dusting(true, json!([UNIT, FILLER]), 1);
            dust_leftmost(&mut s);
            let token = s.unit_at(P1, 1);
            assert_eq!((token.def_id.as_str(), token.radiant), (RUSH, true));
        }

        #[test]
        fn r7783005_a_spell_casts_a_random_2_cost_spell() {
            let mut s = dusting(true, json!([SPELL, FILLER]), 1);
            dust_leftmost(&mut s);
            assert_eq!(first_cast(&s), (CardType::Spell, 2), "a (2) Cost Spell");
        }

        #[test]
        fn r7783005_a_trap_makes_the_opponent_discard_two() {
            let mut s = dusting(true, json!([TRAP, FILLER]), 3);
            dust_leftmost(&mut s);
            assert_eq!(s.hand(P2).len(), 1);
        }

        #[test]
        fn r7783005_a_field_spell_adds_a_radiant_coin() {
            let mut s = dusting(true, json!([FIELD_SPELL, FILLER]), 1);
            dust_leftmost(&mut s);
            let coins: Vec<bool> = s.hand(P1).iter().filter(|card| card.def_id == COIN).map(|card| card.radiant).collect();
            assert_eq!(coins, vec![true]);
        }

        #[test]
        fn r7783005_a_field_trap_makes_it_radiant_and_buffs_it_three_times() {
            let mut s = dusting(true, json!([FIELD_TRAP, HIT_JOB]), 1);
            let job = s.hand(P1)[1].id.clone();
            let before = s.card(job.as_str()).tuning.clone();
            dust_leftmost(&mut s);
            let after = s.card(job.as_str());
            assert!(after.radiant);
            assert_ne!(after.tuning, before, "Buffed");
        }

        #[test]
        fn r7783006_eight_disenchants_give_the_activate() {
            rewarded(true, RADIANT_DISENCHANTS);
        }
    }

    #[test]
    fn r9023000_on_the_field_it_counts_this_turns_disenchants_of_its_cap() {
        let shown = |n: i32| format!("up to 5 times a turn {{{n}/5}}");
        for radiant in [false, true] {
            let mut s = dusting(radiant, json!(vec![FIELD_SPELL; 6]), 2);
            assert_eq!(braced(&s, P1, ID), shown(0));
            for done in 1..=MAX_DUSTS_A_TURN {
                assert!(!disenchantable(&s).is_empty(), "the cap has uses left");
                dust_leftmost(&mut s);
                for viewer in [P1, P2] {
                    assert_eq!(braced(&s, viewer, ID), shown(done));
                }
            }
            assert!(disenchantable(&s).is_empty(), "the cap is spent");
            next_turn(&mut s);
            assert_eq!(braced(&s, P1, ID), shown(0), "an earlier turn's reads as none");
            let held = scenario(json!({ "p1": { "hand": [card_spec(ID, radiant)] }, "p2": idle() }));
            assert_eq!(braced_in_hand(&held, P1, ID), "");
        }
    }
}
