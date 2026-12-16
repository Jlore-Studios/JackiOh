//! SPEC §8.16 VG #108 War Treads (R5865100, R7774001, R384, R4594002, R4591004, R5236000).
//! Activate once a turn (R384), spending a Durability (R5236000): two `ThisTurn` lends to its controller's
//! Units, arrivals included (R4594002's reading, R7774001): Rush (Radiant: Charge), and R4591004's damage
//! immunity, both taken back at §2.2's cleanup.

use jackioh_engine::effects::give_units_keyword_this_turn;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-108";

const USES: i32 = 1;

fn face(radiant: bool) -> Script {
    let (kind, label) = if radiant {
        ("Charge", "Your Units gain Charge and are Immune this turn")
    } else {
        ("Rush", "Your Units gain Rush and are Immune this turn")
    };
    let march = ActivationDecl {
        id: "march".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let turn = ctx.state.turn;
            vec![
                give_units_keyword_this_turn(json_as(json!({ "keyword": { "kind": kind } }))),
                add_player_modifier(json_as(json!({
                    "mod": { "expiry": { "until": "thisTurn", "turn": turn }, "kind": "unitsImmune" },
                }))),
            ]
        }),
    };
    Script {
        activations: vec![march],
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
    use jackioh_engine::prelude::durability_left;

    const BODY: &str = "stand-in (1) 4/4";
    const TOUGH: &str = "stand-in (1) 4/10";
    const WALL: &str = "stand-in (1) 6/20";

    fn treads(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [BODY, BODY, FILLER],
                "field": [TOUGH],
                "backrow": [{ "def": super::ID, "radiant": radiant, "faceUp": true }],
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "field": [WALL], "library": filler(6) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s
    }

    fn march(s: &mut Scenario) -> &mut Scenario {
        s.activate(super::ID, json!({ "ability": "march" }))
    }

    fn has(s: &Scenario, id: &str, kind: KeywordKind) -> bool {
        s.stats(id).keywords.iter().any(|keyword| keyword.kind() == kind)
    }

    fn play_body(s: &mut Scenario, zone: i32) -> String {
        let id = s.hand(P1).iter().find(|card| card.def_id == BODY).expect("a body in hand").id.clone();
        s.play(&id, json!({ "zone": zone }));
        id
    }

    mod base {
        use super::*;

        #[test]
        fn r7774001_its_units_and_later_arrivals_gain_rush_this_turn_only() {
            let mut s = treads(false);
            let standing = s.unit_at(P1, 1).id;
            march(&mut s);
            assert!(has(&s, &standing, KeywordKind::Rush));
            let later = play_body(&mut s, 2);
            assert!(has(&s, &later, KeywordKind::Rush), "a Unit landing later this turn has it too");
            assert!(!s.attacks_of(&later).is_empty());
            s.end_turn();
            assert!(!has(&s, &standing, KeywordKind::Rush), "taken back at the cleanup");
        }

        #[test]
        fn r7774001_r4591004_its_units_take_no_damage_this_turn() {
            let mut s = treads(false);
            let mine = s.unit_at(P1, 1).id;
            let wall = s.unit_at(P2, 1).id;
            march(&mut s);
            s.attack(&mine, &wall);
            assert_eq!(s.card(&mine).damage, 0, "Immune as it strikes the wall");
            s.end_turn();
            let wall = s.unit_at(P2, 1).id;
            s.attack(&wall, &mine);
            assert!(s.card(&mine).damage > 0, "no longer Immune on the opponent's turn");
        }

        #[test]
        fn r384_r5236000_once_a_turn_and_it_spends_a_durability() {
            let mut s = treads(false);
            march(&mut s);
            s.expect_refused(march);
            assert_eq!(durability_left(s.state(), s.card(super::super::ID)), Some(2));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7774001_its_units_gain_charge_so_a_new_one_strikes_the_hero() {
            let mut s = treads(true);
            march(&mut s);
            let later = play_body(&mut s, 2);
            assert!(has(&s, &later, KeywordKind::Charge));
            s.attack(&later, "hero");
            assert!(hero_of(s.state(), P2).health < starting_health_of(s.state(), P2));
        }
    }
}
