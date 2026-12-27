//! SPEC §8.19 VG+ #20 Counter Spell+ (R9663093, R448, R99, R33, R656, R8973000, R1300, R317).
//! Classic #17's Counter: it answers the opponent's `cardAnnounced` of a Spell before it moves, so that never
//! resolves. Then its controller casts a copy with the Spell's face and printed numbers (`cast_copy`, R8973000),
//! every choice random, harm aimed at the enemy side and help at their own (R9663093). Radiant also adds a Radiant
//! copy to hand at `setCost`; a full hand burns it.

use jackioh_engine::effects::{CastHow, CopiedCard, cast_copy};
use jackioh_engine::prelude::*;

pub const ID: &str = "vaingloriousplus-020";

struct Announced {
    instance_id: String,
    def_id: String,
}

fn opponents_spell(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<Announced> {
    match event {
        GameEvent::CardAnnounced { player, instance_id, def_id, card_type: CardType::Spell, .. }
            if *player != ctx.controller =>
        {
            Some(Announced { instance_id: instance_id.clone(), def_id: def_id.clone() })
        }
        _ => None,
    }
}

fn answer(ctx: &EffectContext<'_>, announced: &Announced, radiant: bool) -> Vec<Effect> {
    let countered = counter_play(json_as(json!({
        "target": { "of": "instance", "instanceId": announced.instance_id },
    })));
    // Read before the counter moves it.
    let Some(spell) = find_instance(ctx.state, &announced.instance_id) else {
        return vec![countered];
    };
    let copied = CopiedCard { def_id: announced.def_id.clone(), ..CopiedCard::of(spell) };
    let how = CastHow { random: Some(true), target_enemies: Some(true), ..CastHow::default() };
    let mut effects = vec![countered, cast_copy(how, move |_ctx| Some(copied.clone()))];
    if radiant {
        let mut args = json!({
            "defId": announced.def_id,
            "radiant": true,
            "costOverride": param(ctx, "setCost"),
            "copiedStamp": copied_numbers(ctx.state, &announced.instance_id, &announced.def_id),
        });
        if spell.chinese == Some(true) {
            args["chinese"] = json!(true);
        }
        effects.push(add_to_hand(json_as(args)));
    }
    effects
}

fn face(radiant: bool) -> Script {
    let counter = TriggerDef::new("counter-spell-plus", &[GameEventType::CardAnnounced], move |ctx, event| {
        opponents_spell(ctx, event).map_or_else(Vec::new, |announced| answer(ctx, &announced, radiant))
    })
    .with_when(|ctx, event| opponents_spell(ctx, event).is_some());
    Script {
        triggers: vec![counter],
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
    use crate::testing::*;

    use super::ID;

    /// Hit Job: destroys a Unit its caster names.
    const REMOVAL: &str = HIT_JOB;

    fn board(radiant: bool, hand: usize) -> Scenario {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": {
                "hand": filler(hand),
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": false, "lane": 2 }],
                "field": [{ "def": VANILLA, "lane": 1 }],
                "library": filler(8),
                "health": 20,
            },
            "p2": {
                "hand": [STOCKPILE, REMOVAL, VANILLA, FILLER],
                "field": [{ "def": VANILLA, "lane": 1 }],
                "mana": 10,
                "library": filler(8),
                "health": 20,
            },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    /// Stockpile's copy in P1's hand besides the fillers of the same id: the one priced at (0).
    fn free_copies(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.cost_override == Some(0)).collect()
    }

    #[test]
    fn it_counters_the_spell_and_its_controller_casts_a_copy() {
        for radiant in [false, true] {
            let mut s = board(radiant, 1);
            let spell = s.hand(P2)[0].clone();
            let theirs = s.hand(P2).len();
            s.play(&spell, json!({}));
            s.expect_in_zone(&spell, "graveyard");
            assert_eq!(s.count(GameEventType::Countered), 1);
            assert_eq!(s.hand(P2).len(), theirs - 1, "the opponent's drew nothing");
            let resolved: Vec<PlayerId> = s
                .events()
                .iter()
                .filter_map(|event| match event {
                    GameEvent::CardResolved { player, def_id, .. } if def_id == STOCKPILE => Some(*player),
                    _ => None,
                })
                .collect();
            assert_eq!(resolved, [P1], "the copy alone resolves, for the trap's controller");
        }
    }

    #[test]
    fn r9663093_the_copy_s_harm_goes_to_the_enemy_side() {
        for radiant in [false, true] {
            let mut s = board(radiant, 1);
            let (mine, theirs) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
            s.play(REMOVAL, json!({ "targets": pick::instance(&mine) }));
            assert!(s.unit(P1, 1).is_some(), "the Unit it named is safe");
            assert!(s.unit(P2, 1).is_none_or(|unit| unit.id != theirs.id), "the caster's own is hit");
        }
    }

    #[test]
    fn radiant_adds_a_radiant_copy_that_costs_0() {
        let mut s = board(true, 1);
        let spell = s.hand(P2)[0].clone();
        s.play(&spell, json!({}));
        let copies = free_copies(&s);
        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0].def_id, STOCKPILE);
        assert!(copies[0].radiant);

        let mut s = board(false, 1);
        let spell = s.hand(P2)[0].clone();
        s.play(&spell, json!({}));
        assert!(free_copies(&s).is_empty());
    }

    #[test]
    fn a_full_hand_burns_the_radiant_copy() {
        let mut s = board(true, HAND_CAP as usize);
        let spell = s.hand(P2)[0].clone();
        s.play(&spell, json!({}));
        assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
        assert!(free_copies(&s).is_empty());
    }

    #[test]
    fn a_unit_does_not_reveal_it() {
        let mut s = board(false, 1);
        s.play(VANILLA, json!({ "zone": 3 }));
        assert_eq!(s.count(GameEventType::Countered), 0);
        assert!(s.backrow(P1, 2).is_some());
    }
}
