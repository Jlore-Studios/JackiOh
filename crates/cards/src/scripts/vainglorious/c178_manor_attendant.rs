//! SPEC §8.16 VG #178 Manor Attendant (R5865100, R7758000, R9652001, R9652004, R8394000; §6.3, R455, R458, R766,
//! R7782002, R767000).
//! Disciple of #177 Malene (`disciple_cry`). Death: each Malene in its controller's hand costs less, for good; and with
//! one in their graveyard, a price rule on the opponent's Units through their next turn (`add_cost_rule`, R458).

use jackioh_engine::prelude::*;
use jackioh_engine::query::zone_cards;
use jackioh_engine::zones::OffFieldZone;

use crate::disciples::disciple_cry;

pub const ID: &str = "vainglorious-178";

const MALENE: &str = "vainglorious-177";

/// R9652004: each half reads its own pile, so both may apply.
fn death(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let malenes = |zone| -> Vec<CardInstance> {
        zone_cards(ctx.state, ctx.controller, zone)
            .iter()
            .filter(|card| identity_of(&card.def_id) == MALENE)
            .cloned()
            .collect()
    };
    let mut effects: Vec<Effect> = malenes(OffFieldZone::Hand)
        .into_iter()
        .map(|card| {
            set_cost_mod(json_as(json!({
                "target": { "of": "instance", "instanceId": card.id },
                "amount": -param(&*ctx, "discount"),
            })))
        })
        .collect();
    if !malenes(OffFieldZone::Graveyard).is_empty() {
        effects.push(add_cost_rule(json_as(json!({
            "player": "enemy",
            "rule": { "types": ["Unit"], "amount": param(&*ctx, "tax") },
            "lasts": "theirNextTurn",
        }))));
    }
    effects
}

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(disciple_cry(MALENE, radiant, |_, _| vec![])),
        death: Some(hook(death)),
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

    use super::{ID, MALENE};

    const KILL: &str = "core-016"; // Hit Job: the removal
    const UNIT: &str = "stand-in (3) 2/2";
    const OFF: i32 = 1;
    const RADIANT_OFF: i32 = 2;

    fn board(radiant: bool, library: Value, graveyard: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, KILL], "mana": 10, "library": library, "graveyard": graveyard },
            "p2": { "hand": [UNIT], "library": filler(4) },
        }))
    }

    fn cost_of(s: &Scenario, player: PlayerId, def_id: &str) -> i32 {
        let card = s.hand(player).into_iter().find(|card| card.def_id == def_id).expect("in hand");
        jackioh_engine::mana::effective_cost(s.state(), &card, Default::default())
    }

    fn kill_the_attendant(s: &mut Scenario) {
        let attendant = s.unit_at(P1, 1);
        s.play(KILL, pick::targets(pick::instance(&attendant)));
    }

    fn adds_malene_then_its_death_lowers_her(radiant: bool, off: i32) {
        let mut s = board(radiant, json!(filler(4)), json!([]));
        s.play(ID, json!({}));
        let malene = s.hand(P1).into_iter().find(|card| card.def_id == MALENE).expect("Malene added");
        assert_eq!(malene.radiant, radiant);
        let printed = cost_of(&s, P1, MALENE);
        kill_the_attendant(&mut s);
        assert_eq!(cost_of(&s, P1, MALENE), printed - off, "its Death lowered Malene");
        assert_eq!(cost_of(&s, P2, UNIT), 3, "no Malene in the graveyard, no surcharge");
    }

    /// The Cry adds a Malene though one lies in the graveyard, so the Death does both.
    fn with_malene_in_the_graveyard_its_death_does_both(radiant: bool, by: i32) {
        let mut s = board(radiant, json!(filler(4)), json!([MALENE]));
        s.play(ID, json!({}));
        let printed = cost_of(&s, P1, MALENE);
        assert_eq!(s.pile(P1, "graveyard").iter().filter(|card| card.def_id == MALENE).count(), 1, "left where it lay");
        s.end_turn();
        assert_eq!(cost_of(&s, P2, UNIT), 3, "nothing before its Death");
        s.end_turn();
        kill_the_attendant(&mut s);
        assert_eq!(cost_of(&s, P1, MALENE), printed - by);
        s.end_turn();
        assert_eq!(cost_of(&s, P2, UNIT), 3 + by, "during the opponent's next turn");
        s.end_turn();
        s.end_turn();
        assert_eq!(cost_of(&s, P2, UNIT), 3, "only that turn");
    }

    mod base {
        use super::*;

        #[test]
        fn r8394000_its_view_always_marks_its_death() {
            let mut s = board(false, json!(filler(4)), json!([MALENE]));
            s.play(ID, json!({}));
            let view = view_for(s.state(), P2);
            assert_eq!(view.opponent.units[0].as_ref().expect("the Attendant in lane 1").has_death, Some(true));
        }

        #[test]
        fn r9652001_a_malene_in_the_deck_stays_there_undiscounted() {
            let mut s = board(false, json!([MALENE, FILLER, FILLER]), json!([]));
            s.play(ID, json!({}));
            kill_the_attendant(&mut s);
            let left: Vec<CardInstance> =
                s.pile(P1, "library").into_iter().filter(|card| card.def_id == MALENE).collect();
            assert_eq!(left.iter().map(|card| card.cost_mod).collect::<Vec<_>>(), [0]);
        }

        #[test]
        fn r9652004_adds_malene_and_its_death_lowers_her() {
            adds_malene_then_its_death_lowers_her(false, OFF);
        }

        #[test]
        fn r9652004_with_malene_in_the_graveyard_enemy_units_cost_more_next_turn_too() {
            with_malene_in_the_graveyard_its_death_does_both(false, OFF);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r9652004_adds_a_radiant_malene_and_its_death_lowers_her_by_2() {
            adds_malene_then_its_death_lowers_her(true, RADIANT_OFF);
        }

        #[test]
        fn r9652004_with_malene_in_the_graveyard_enemy_units_cost_2_more_next_turn_too() {
            with_malene_in_the_graveyard_its_death_does_both(true, RADIANT_OFF);
        }
    }
}
