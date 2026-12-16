//! SPEC §8.16 VG #200 In Pursuit of Arcane Dust (R5865100, R7758000, R7783005, R7783006, R7760020, R1854000,
//! R452, R64, R242, R384, R386).
//! Aura: its controller's leftmost hand card has Disenchant (R7760020). A Disenchant of theirs whose card
//! left the leftmost slot (`disenchanted_leftmost`, R7783005), by this grant or its own, runs the line for
//! the card's printed type: a Spell casts a random (`spellCost`) Cost Spell (R452); a Unit summons a Rush
//! Token (R64), Radiant on the Radiant face; a Trap makes the opponent discard `DISCARDS` at random
//! (`RADIANT_DISCARDS`); a Field Spell adds The Coin (Radiant on the Radiant face); a Field Trap makes a
//! random non-Radiant card in its controller's hand Radiant, the Radiant face then Buffing it `BUFFS` times.
//! "Anything else" never happens: the five types are all of them.
//! Quest (one stage, R1854000): `DISENCHANTS` Disenchants of its controller's (`RADIANT_DISENCHANTS`),
//! any card (R7783006). Reward: the Field Spell keeps an Activate, once a turn (R384), sending the
//! opponent's leftmost hand card to its owner's graveyard as a Disenchant with no effect for anyone
//! (`send_leftmost_hand_card_to_graveyard`, R7783006).

use jackioh_engine::effects::{
    AddToHandArgs, RememberArgs, TuneArgs, add_to_hand, cast_random, discard_random, remember, set_radiant,
    summon, upgrade,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-200";

const RUSH_TOKEN: &str = "core-t-rush";
const COIN: &str = "core-t-coin";
/// The Trap line's discards.
const DISCARDS: i32 = 1;
const RADIANT_DISCARDS: i32 = 2;
/// The Radiant Field Trap line's Buffs.
const BUFFS: i32 = 3;
/// "Quest: Disenchant 12 cards" (Radiant 8), printed: a quest goal reads no tuning.
const DISENCHANTS: i32 = 12;
const RADIANT_DISENCHANTS: i32 = 8;
/// The quest's one stage.
const STAGE: u32 = 1;
/// Memory: the reward is the card's.
const REWARDED: &str = "rewarded";

fn stages(count: i32) -> Vec<QuestStage> {
    json_as(json!([{
        "name": "Arcane Dust",
        "goals": [{ "id": "dust", "text": format!("Disenchant {count} cards"),
                    "goal": { "kind": "disenchants", "count": count } }],
        "reward": { "id": "dust",
                    "text": "Gain \"Activate: Disenchant the leftmost card in your opponent's hand.\"" },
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
            "count": if radiant { RADIANT_DISCARDS } else { DISCARDS },
            "player": "enemy",
        })))],
        CardType::FieldSpell => vec![add_to_hand(AddToHandArgs {
            def_id: Some(COIN.to_string()),
            radiant: radiant.then_some(true),
            ..AddToHandArgs::default()
        })],
        CardType::FieldTrap => {
            let plain: Vec<String> = ctx.state.players[ctx.controller]
                .hand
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
                    times: Some(BUFFS),
                    ..TuneArgs::default()
                }));
            }
            effects
        }
    }
}

fn dust(radiant: bool) -> TriggerDef {
    TriggerDef::new("vg-200-dust", &[GameEventType::Disenchanted], move |ctx, event| {
        let GameEvent::Disenchanted { def_id, .. } = event else {
            return Vec::new();
        };
        let card_type = def_of(Some(&*ctx.state), def_id).type_;
        line(ctx, card_type, radiant)
    })
    .with_when(|ctx, event| {
        disenchanted_leftmost(event) && disenchanted_card(event).is_some_and(|(player, _)| player == ctx.controller)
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

fn leftmost_aura() -> AuraHook {
    aura_hook(|args| {
        let controller = args.self_.controller;
        let Some(leftmost) = args.state.players[controller].hand.first().map(|card| card.id.clone()) else {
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

fn face(radiant: bool) -> Script {
    Script {
        aura: Some(leftmost_aura()),
        stages: stages(if radiant { RADIANT_DISENCHANTS } else { DISENCHANTS }),
        triggers: vec![dust(radiant), reward()],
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
            run: hook(|_ctx| vec![send_leftmost_hand_card_to_graveyard(PlayerSpec::Enemy)]),
        }],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{DISENCHANTS, ID, RADIANT_DISENCHANTS};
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

    fn rewarded(radiant: bool, count: i32) {
        let hand: Vec<Value> = (0..count).map(|_| json!(FIELD_SPELL)).collect();
        let mut s = dusting(radiant, json!(hand), 3);
        for _ in 0..count - 1 {
            dust_leftmost(&mut s);
        }
        assert!(s.activations_of(ID).is_empty(), "no reward before the last");
        dust_leftmost(&mut s);
        assert!(!s.activations_of(ID).is_empty(), "the reward's Activate");
        let target = s.hand(P2)[0].id.clone();
        s.activate(ID, json!({}));
        s.expect_in_zone(target.as_str(), "graveyard");
        assert_eq!(s.hand(P2).len(), 2);
    }

    #[test]
    fn r7783005_only_the_leftmost_card_has_disenchant() {
        let s = dusting(false, json!([FILLER, FILLER, FILLER]), 1);
        assert_eq!(disenchantable(&s), vec![leftmost(&s)]);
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
}
