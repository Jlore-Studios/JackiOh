//! SPEC §8.16 VG #14 Teleport Beans (R5865654, R747, R1185003, R1870007).
//! One declared Unit, either side, to its controller's hand (`bounce`, R747; Radiant: the caster's,
//! `take_to_hand`, R1185003), made Radiant, keeping Rush (Radiant: Charge) in every zone (R1870007). A unit
//! token ceases on the way (R11). Jacobi (#111) is passed by (R7780003).

use jackioh_engine::effects::{bounce, gain_keyword_for_good, take_to_hand};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-014";

const JACOBI: &str = "vainglorious-111";

fn face(radiant: bool) -> Script {
    Script {
        // R656: making a Unit Radiant helps, so a random cast (S++ #24 Jelly Bean Jar's) aims it at friends.
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Help),
            ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))
        }],
        cry: Some(hook(move |ctx| {
            let Some(Selection::Instance { instance_id }) = ctx.targets.first().cloned() else {
                return vec![];
            };
            if find_instance(&*ctx.state, &instance_id).is_some_and(|unit| identity_of(&unit.def_id) == JACOBI) {
                return vec![];
            }
            let target = json!({ "target": { "of": "chosen" }, "radiant": true });
            let (moved, keyword) = if radiant {
                (take_to_hand(json_as(target)), json!({ "kind": "Charge" }))
            } else {
                (bounce(json_as(target)), json!({ "kind": "Rush" }))
            };
            vec![
                moved,
                gain_keyword_for_good(json_as(json!({ "keyword": keyword, "instanceId": instance_id }))),
            ]
        })),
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

    const BODY: &str = "stand-in (1) 4/4 R12/12";

    fn beans(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": super::ID, "radiant": radiant }, FILLER],
                "field": [BODY],
                "library": filler(4),
            },
            "p2": { "hand": [FILLER], "field": [BODY], "library": filler(4) },
        }))
    }

    fn has(s: &Scenario, id: &str, kind: KeywordKind) -> bool {
        s.stats(id).keywords.iter().any(|keyword| keyword.kind() == kind)
    }

    mod base {
        use super::*;

        #[test]
        fn r5865654_its_own_unit_comes_back_radiant_with_rush_and_can_attack_when_played() {
            let mut s = beans(false);
            let mine = s.unit_at(P1, 1);
            s.play(super::super::ID, json!({ "targets": [{ "pick": "instance", "instanceId": mine.id }] }));
            let held = s.card(&mine.id).clone();
            assert_eq!(held.zone, Zone::Hand { player: P1 });
            assert!(held.radiant);
            s.play(&mine.id, json!({ "zone": 2 }));
            assert!(has(&s, &mine.id, KeywordKind::Rush));
            s.expect_stats(&mine.id, json!({ "attack": 12, "health": 12 }));
            assert!(!s.attacks_of(&mine.id).is_empty(), "Rush lets it attack the Unit facing it");
        }

        #[test]
        fn r5865654_r747_an_enemy_unit_goes_back_to_its_controllers_hand_radiant() {
            let mut s = beans(false);
            let theirs = s.unit_at(P2, 1);
            s.play(super::super::ID, json!({ "targets": [{ "pick": "instance", "instanceId": theirs.id }] }));
            let held = s.card(&theirs.id).clone();
            assert_eq!(held.zone, Zone::Hand { player: P2 });
            assert!(held.radiant);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865654_an_enemy_unit_comes_to_the_casters_hand_radiant_with_charge() {
            let mut s = beans(true);
            let theirs = s.unit_at(P2, 1);
            s.play(super::super::ID, json!({ "targets": [{ "pick": "instance", "instanceId": theirs.id }] }));
            let held = s.card(&theirs.id).clone();
            assert_eq!(held.zone, Zone::Hand { player: P1 });
            assert_eq!(held.owner, P1);
            assert!(held.radiant);
            s.play(&theirs.id, json!({ "zone": 2 }));
            assert!(has(&s, &theirs.id, KeywordKind::Charge));
            assert!(!s.attacks_of(&theirs.id).is_empty(), "Charge lets it attack the hero of an empty side");
        }
    }
}
