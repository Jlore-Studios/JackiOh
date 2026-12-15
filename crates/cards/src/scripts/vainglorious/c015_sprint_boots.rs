//! SPEC §8.16 VG #15 Sprint Boots (R5865655, R384, R5236000).
//! Activate once a turn (R384): one declared Unit, either side, is granted Rush (Radiant: Charge) for good
//! (`grant_keyword`, §10.4 layer 4). Each use spends one Durability, the engine's keyword (R5236000), and
//! at 0 the Boots go to the graveyard.

use jackioh_engine::effects::grant_keyword;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-015";

const USES: i32 = 1;

fn face(radiant: bool) -> Script {
    let (kind, label) = if radiant { ("Charge", "Give a Unit Charge") } else { ("Rush", "Give a Unit Rush") };
    let sprint = ActivationDecl {
        id: "sprint".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))],
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| {
            vec![grant_keyword(json_as(json!({ "target": { "of": "chosen" }, "keyword": { "kind": kind } })))]
        }),
    };
    Script {
        activations: vec![sprint],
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

    const BODY: &str = "stand-in (1) 4/4";

    fn boots(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [BODY, BODY, BODY, FILLER],
                "backrow": [{ "def": super::ID, "radiant": radiant, "faceUp": true }],
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "field": [BODY], "library": filler(6) },
        }))
    }

    fn has(s: &Scenario, id: &str, kind: KeywordKind) -> bool {
        s.stats(id).keywords.iter().any(|keyword| keyword.kind() == kind)
    }

    fn sprint<'a>(s: &'a mut Scenario, id: &str) -> &'a mut Scenario {
        s.activate(super::ID, json!({ "ability": "sprint", "targets": [{ "pick": "instance", "instanceId": id }] }))
    }

    fn play_body(s: &mut Scenario, zone: i32) -> String {
        let id = s.hand(P1).iter().find(|card| card.def_id == BODY).expect("a body in hand").id.clone();
        s.play(&id, json!({ "zone": zone }));
        id
    }

    mod base {
        use super::*;

        #[test]
        fn r5865655_r384_gives_a_unit_rush_once_a_turn_so_it_attacks_the_turn_it_lands() {
            let mut s = boots(false);
            let body = play_body(&mut s, 1);
            assert!(s.attacks_of(&body).is_empty());
            sprint(&mut s, &body);
            assert!(has(&s, &body, KeywordKind::Rush));
            assert!(!s.attacks_of(&body).is_empty());
            let other = play_body(&mut s, 2);
            s.expect_refused(|s| sprint(s, &other));
        }

        #[test]
        fn r5865655_r5236000_three_uses_spend_its_durability_and_it_goes_to_the_graveyard() {
            let mut s = boots(false);
            for zone in 1..=3 {
                let body = play_body(&mut s, zone);
                sprint(&mut s, &body);
                s.end_turn();
                s.end_turn();
            }
            s.expect_in_zone(super::super::ID, "graveyard");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865655_gives_a_unit_charge_so_it_may_attack_the_hero_the_turn_it_lands() {
            let mut s = boots(true);
            let body = play_body(&mut s, 2);
            sprint(&mut s, &body);
            assert!(has(&s, &body, KeywordKind::Charge));
            s.attack(&body, "hero");
            assert!(hero_of(s.state(), P2).health < starting_health_of(s.state(), P2));
        }
    }
}
