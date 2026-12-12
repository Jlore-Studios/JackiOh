//! SPEC §8.12 S+ #94 PIP (R1420, R3535000, R3550006, R3557006, R4996000).
//! A declared target: any Unit on either side (R81). `kill_deadline` (R3550006, E6) holds it to the end of
//! its controller's `count`th turn from now (R3557006): a Unit that destroys a Unit by then keeps its life,
//! one that does not is destroyed (an Indestructible one is not, R46). On a failure the Radiant face adds
//! `the` The Coins (§7) to the caster's hand, a full hand burning the rest (§2.4).

use jackioh_engine::effects::kill_deadline;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-094";

fn pip(radiant: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))],
        cry: Some(hook(move |ctx| {
            let (turns, coins) = if radiant {
                (param(ctx, "count2"), Some(param(ctx, "the")))
            } else {
                (param(ctx, "count"), None)
            };
            vec![kill_deadline(json_as(json!({
                "target": { "of": "chosen" },
                "coinsOnFail": coins,
                "turns": turns,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: pip(false),
        radiant: pip(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const COIN: &str = "core-t-coin";
    const FIGHTER: &str = "stand-in (1) 5/5";
    const PREY: &str = "stand-in (1) 1/1";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "pip",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "field": [FIGHTER], "library": filler(8), "mana": 10 },
            "p2": { "hand": [FILLER], "field": [PREY], "library": filler(8) },
        }))
    }

    fn coins(s: &Scenario, player: PlayerId) -> usize {
        s.hand(player).iter().filter(|card| card.def_id == COIN).count()
    }

    #[test]
    fn a_unit_that_gets_a_kill_in_time_lives() {
        crate::register_all();
        let mut s = board(false);
        let fighter = s.unit_at(P1, 1).id;
        let prey = s.unit_at(P2, 1).id;
        s.play(ID, pick::targets(pick::id(&fighter)));
        s.attack(fighter.as_str(), prey.as_str());
        s.end_turn().end_turn().end_turn();
        s.expect_in_zone(fighter.as_str(), "field");
        assert_eq!(coins(&s, P1), 0);
    }

    #[test]
    fn a_unit_without_a_kill_is_destroyed_and_the_base_face_adds_no_coin() {
        crate::register_all();
        let mut s = board(false);
        let fighter = s.unit_at(P1, 1).id;
        s.play(ID, pick::targets(pick::id(&fighter)));
        s.end_turn().end_turn().end_turn();
        s.expect_in_zone(fighter.as_str(), "graveyard");
        assert_eq!(coins(&s, P1), 0);
    }

    #[test]
    fn radiant_adds_three_coins_when_it_fails() {
        crate::register_all();
        let mut s = board(true);
        let fighter = s.unit_at(P1, 1).id;
        s.play(ID, pick::targets(pick::id(&fighter)));
        s.end_turn().end_turn().end_turn();
        s.expect_in_zone(fighter.as_str(), "graveyard");
        assert_eq!(coins(&s, P1), 3);
    }

    // The usual play: the plan goes on an enemy Unit, so its deadline runs on the enemy's turns and a
    // Radiant failure pays the caster, not the target's controller (R3550006).
    #[test]
    fn an_enemy_unit_without_a_kill_is_destroyed_at_the_end_of_its_controllers_turn() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = board(radiant);
            let fighter = s.unit_at(P1, 1).id;
            let prey = s.unit_at(P2, 1).id;
            s.play(ID, pick::targets(pick::id(&prey)));
            s.end_turn();
            s.expect_in_zone(prey.as_str(), "field");
            s.end_turn();
            s.expect_in_zone(prey.as_str(), "graveyard");
            s.expect_in_zone(fighter.as_str(), "field");
            assert_eq!(coins(&s, P1), if radiant { 3 } else { 0 }, "radiant {radiant}");
            assert_eq!(coins(&s, P2), 0, "radiant {radiant}");
        }
    }

    #[test]
    fn an_enemy_unit_that_gets_a_kill_in_time_lives_and_pays_no_coin() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "seed": "pip-enemy",
                "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "field": [PREY], "library": filler(8), "mana": 10 },
                "p2": { "hand": [FILLER], "field": [FIGHTER], "library": filler(8) },
            }));
            let prey = s.unit_at(P1, 1).id;
            let fighter = s.unit_at(P2, 1).id;
            s.play(ID, pick::targets(pick::id(&fighter)));
            s.end_turn();
            s.attack(fighter.as_str(), prey.as_str());
            s.end_turn().end_turn();
            s.expect_in_zone(fighter.as_str(), "field");
            assert_eq!(coins(&s, P1), 0, "radiant {radiant}");
            assert_eq!(coins(&s, P2), 0, "radiant {radiant}");
        }
    }

    #[test]
    fn r3557006_two_turns_on_an_enemy_unit_give_two_of_its_controllers_turns() {
        crate::register_all();
        let mut s = board(false);
        let prey = s.unit_at(P2, 1).id;
        set_param(s.card_mut(ID), "count", 2);
        s.play(ID, pick::targets(pick::id(&prey)));
        s.end_turn().end_turn();
        s.expect_in_zone(prey.as_str(), "field");
        s.end_turn().end_turn();
        s.expect_in_zone(prey.as_str(), "graveyard");
    }

    #[test]
    fn r3557006_two_turns_give_two_of_its_controllers_turns() {
        crate::register_all();
        let mut s = board(false);
        let fighter = s.unit_at(P1, 1).id;
        set_param(s.card_mut(ID), "count", 2);
        s.play(ID, pick::targets(pick::id(&fighter)));
        s.end_turn().end_turn().end_turn();
        s.expect_in_zone(fighter.as_str(), "field");
        s.end_turn().end_turn();
        s.expect_in_zone(fighter.as_str(), "graveyard");
    }
}
