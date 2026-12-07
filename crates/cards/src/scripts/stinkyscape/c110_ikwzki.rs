//! S #110 iKwzki (SPEC §8.10 row 110; R1, R62, R76, R81, R82, R174, R437, R767000, R1850001, R5347001).
//! Cry: `duo_radiant` on a declared permanent of its own side, face-down or not, carrying the public
//! gold `duo` mark (R437), made Radiant at its marker's next turn unless it left the field (R174), even
//! after this card left (R76). Radiant: `squad_radiant` over every permanent, unit tops in lane order
//! then the backrow, passing by a Radiant face-up card (this card among them) or a Dormant one (ST-S17-10).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-110";

/// The faces; `side`: whose permanents the base face's Duo may name ("ally", "any" before R5347001).
fn ikwzki(side: &str) -> CardScripts {
    CardScripts {
        base: Script {
            targets: vec![TargetDecl::target(1, 1, json!({ "side": side, "of": ["unit", "backrow"] }))],
            cry: Some(hook(|_ctx| vec![duo_radiant(DuoRadiantArgs::default())])),
            ..Script::default()
        },
        radiant: Script {
            cry: Some(hook(|_ctx| vec![squad_radiant()])),
            ..Script::default()
        },
    }
}

pub fn script() -> CardScripts {
    ikwzki("ally")
}

/// R767000: the base face's Duo named either side's permanent; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_kept_5347() -> CardScripts {
    ikwzki("any")
}

#[cfg(test)]
mod tests {
    use jackioh_engine::effects::DUO_MARK;
    use jackioh_engine::marks::marks_on;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const VANILLA: &str = "core-008"; // Mr. Vanilla
    const ARMOR: &str = "core-073"; // Anti-oneshot Armor: a Field Spell
    const HIT_JOB: &str = "core-016"; // Hit Job: destroy a Unit
    const FILLER: &str = "core-005";
    const TRAP: &str = "core-041"; // Sheepish: a Trap, to set face-down

    fn board(radiant: bool, p2_hand: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                "field": [{ "def": VANILLA, "lane": 2 }],
                "backrow": [ARMOR],
                "library": filler(6),
                "mana": 10,
            },
            "p2": { "hand": p2_hand, "field": [VANILLA], "library": filler(6), "mana": 10 },
        }))
    }

    fn duo_marked(s: &Scenario, card: &CardInstance) -> bool {
        marks_on(s.state(), &card.id).iter().any(|mark| mark.mark == DUO_MARK)
    }

    fn pick(card: &CardInstance) -> Value {
        json!({ "targets": [{ "pick": "instance", "instanceId": card.id }], "zone": 1 })
    }

    #[test]
    fn r1850001_r5347001_the_chosen_permanent_of_yours_is_marked_and_made_radiant_at_your_next_turn() {
        let mut s = board(false, json!([FILLER]));
        let mine = s.unit_at(P1, 2);
        s.play(ID, pick(&mine));
        assert!(duo_marked(&s, &mine));
        assert!(!s.card(&mine).radiant);
        s.end_turn();
        assert!(!s.card(&mine).radiant, "not at the opponent's turn");
        s.end_turn();
        assert!(s.card(&mine).radiant);
        assert!(!duo_marked(&s, &mine));
        let theirs = s.unit_at(P2, 1);
        assert!(!s.card(&theirs).radiant, "only the chosen one");
        s.expect_stats(ID, json!({ "attack": 6, "health": 6 }));
    }

    /// R5347001: the base face's Duo names only a permanent you control.
    #[test]
    fn r5347001_no_enemy_permanent_is_offered() {
        let s = board(false, json!([FILLER]));
        let theirs = s.unit_at(P2, 1).id;
        let targets = s.play_targets(ID);
        let picks = pick::instance_ids(&targets);
        assert!(!picks.is_empty(), "your own permanents are offered");
        assert!(!picks.contains(&theirs), "the enemy's Unit is not");
    }

    /// R767000: the kept script still Duos an enemy permanent.
    #[test]
    fn r767000_the_kept_script_still_duos_an_enemy_permanent() {
        crate::under_kept(ID, super::script_kept_5347(), || {
            let mut s = board(false, json!([FILLER]));
            let theirs = s.unit_at(P2, 1);
            s.play(ID, pick(&theirs));
            assert!(duo_marked(&s, &theirs));
            s.end_turn();
            s.end_turn();
            assert!(s.card(&theirs).radiant);
        });
    }

    #[test]
    fn r1850001_a_backrow_card_of_yours_may_be_chosen() {
        let mut s = board(false, json!([FILLER]));
        let armor = s.backrow(P1, 1).expect("the Field Spell");
        s.play(ID, pick(&armor));
        s.end_turn();
        s.end_turn();
        assert!(s.card(&armor).radiant);
    }

    #[test]
    fn r76_made_radiant_even_after_this_card_has_left() {
        let mut s = board(false, json!([HIT_JOB, FILLER]));
        let mine = s.unit_at(P1, 2);
        s.play(ID, pick(&mine));
        s.end_turn();
        let ikwzki = s.card(ID).id.clone();
        s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": ikwzki }] }));
        s.expect_in_zone(ID, "graveyard");
        s.end_turn();
        assert!(s.card(&mine).radiant);
    }

    #[test]
    fn r1850001_a_face_down_permanent_of_yours_may_be_chosen() {
        let mut s = scenario(json!({
            "p1": {
                "hand": [ID, FILLER],
                "backrow": [{ "def": TRAP, "faceUp": false }],
                "library": filler(6),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": filler(6), "mana": 10 },
        }));
        let trap = s.backrow(P1, 1).expect("the face-down Trap");
        s.play(ID, pick(&trap));
        s.end_turn();
        s.end_turn();
        assert!(s.card(&trap).radiant);
    }

    #[test]
    fn r174_one_that_left_the_field_meanwhile_is_not_made_radiant() {
        let mut s = board(false, json!([HIT_JOB, FILLER]));
        let mine = s.unit_at(P1, 2);
        s.play(ID, pick(&mine));
        s.end_turn();
        s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": mine.id }] }));
        s.end_turn();
        assert!(!s.card(&mine).radiant);
    }

    #[test]
    fn r275_radiant_12_12_squads_every_permanent_of_yours_never_the_enemys() {
        let mut s = board(true, json!([FILLER]));
        s.play(ID, json!({ "zone": 1 }));
        let mine = s.unit_at(P1, 2);
        let armor = s.backrow(P1, 1).expect("the Field Spell");
        let theirs = s.unit_at(P2, 1);
        let me = s.unit_at(P1, 1);
        assert!(duo_marked(&s, &mine) && duo_marked(&s, &armor));
        assert!(!duo_marked(&s, &me), "Radiant already, passed by");
        assert!(!duo_marked(&s, &theirs));
        s.end_turn();
        s.end_turn();
        assert!(s.card(&mine).radiant && s.card(&armor).radiant);
        assert!(!s.card(&theirs).radiant);
        s.expect_stats(ID, json!({ "attack": 12, "health": 12 }));
    }

    #[test]
    fn radiant_a_dormant_permanent_is_passed_by() {
        let mut s = board(true, json!([FILLER]));
        let sleeper = s.unit_at(P1, 2);
        s.card_mut(&sleeper).slumber = Some(Slumber { turns: Some(3) });
        s.play(ID, json!({ "zone": 1 }));
        assert!(!duo_marked(&s, &sleeper), "Dormant, passed by");
        let armor = s.backrow(P1, 1).expect("the Field Spell");
        assert!(duo_marked(&s, &armor));
    }
}
