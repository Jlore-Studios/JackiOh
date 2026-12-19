//! SPEC §8.16 VG #134 Travel Boots (R5865100, R7774004, R384, R5236000, R5236002, R116).
//! Aura: its controller's Units whose Attack is `attack` or less have Rush, the Attack read through §10.4's
//! layers 1 to 4, before auras (R116's read, R7774004), so no aura's Attack decides it. Activate once a turn
//! (R384), spending a Durability (R5236000), spent out to the graveyard (R5236002): a declared friendly Unit
//! is transformed into Core's Rush Token, Radiant on the Radiant face.

use jackioh_engine::effects::transform;
use jackioh_engine::layers::stats_with_buffs;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-134";

const RUSH_TOKEN: &str = "core-t-rush";
const USES: i32 = 1;

fn rush_aura() -> AuraHook {
    aura_hook(|args: HookArgs<'_>| {
        let controller = args.self_.controller;
        let most = param(&args, "attack");
        let state = args.state;
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| {
                unit.controller == controller
                    && matches!(unit.zone, Zone::Field { .. })
                    && card_type_of(state, unit) == CardType::Unit
                    && stats_with_buffs(state, unit).attack <= most
            }),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Rush]),
                ..StatMod::default()
            },
        }]
    })
}

fn face(radiant: bool) -> Script {
    let retire = ActivationDecl {
        id: "transform".to_string(),
        label: if radiant {
            "Transform a friendly Unit into a Radiant Rush Token".to_string()
        } else {
            "Transform a friendly Unit into a Rush Token".to_string()
        },
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "ally", "of": ["unit"] }))],
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| {
            vec![transform(json_as(json!({
                "target": { "of": "chosen" },
                "defId": RUSH_TOKEN,
                "radiant": radiant,
            })))]
        }),
    };
    Script {
        aura: Some(rush_aura()),
        activations: vec![retire],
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

    const SMALL: &str = "stand-in (1) 3/3";
    const MID: &str = "stand-in (1) 6/6";
    const BIG: &str = "stand-in (1) 7/7";

    fn booted(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [SMALL, MID, BIG, FILLER],
                "backrow": [{ "def": super::ID, "radiant": radiant, "faceUp": true }],
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "field": [SMALL], "library": filler(6) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s
    }

    /// VG #20 Book of Eulogies: "Aura: Your Units have +{attack} Attack."
    const ATTACK_AURA: &str = "vainglorious-020";

    /// R7774004: Travel Boots beside an Attack aura of the same face, a Unit of `def` played under both; the
    /// Unit, then the opponent's, which no aura of P1's reaches.
    fn under_an_attack_aura(radiant: bool, def: &str) -> (Scenario, String, String) {
        let mut s = scenario(json!({
            "p1": {
                "hand": [def, FILLER],
                "backrow": [
                    { "def": super::ID, "radiant": radiant, "faceUp": true, "lane": 1 },
                    { "def": ATTACK_AURA, "radiant": radiant, "faceUp": true, "lane": 2 },
                ],
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "field": [def], "library": filler(6) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        let ours = play(&mut s, def, 1);
        let theirs = s.unit_at(P2, 1).id;
        (s, ours, theirs)
    }

    /// The aura raised the Unit's Attack past Travel Boots' bound, and it keeps Rush all the same.
    fn assert_an_auras_attack_does_not_count(radiant: bool, def: &str) {
        let (s, ours, theirs) = under_an_attack_aura(radiant, def);
        assert!(s.stats(&ours).attack > s.stats(&theirs).attack, "the aura raised its Attack");
        assert!(rushes(&s, &ours), "its Attack before auras decides Rush (R7774004)");
    }

    fn play(s: &mut Scenario, def: &str, zone: i32) -> String {
        let id = s.hand(P1).iter().find(|card| card.def_id == def).expect("in hand").id.clone();
        s.play(&id, json!({ "zone": zone }));
        id
    }

    fn rushes(s: &Scenario, id: &str) -> bool {
        s.stats(id).keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Rush)
    }

    fn retire(s: &mut Scenario, id: &str) {
        s.activate(super::ID, json!({ "ability": "transform", "targets": [{ "pick": "instance", "instanceId": id }] }));
    }

    mod base {
        use super::*;

        #[test]
        fn r7774004_its_units_with_3_or_less_attack_have_rush() {
            let mut s = booted(false);
            let small = play(&mut s, SMALL, 1);
            let mid = play(&mut s, MID, 2);
            assert!(rushes(&s, &small));
            assert!(!s.attacks_of(&small).is_empty());
            assert!(!rushes(&s, &mid));
            let theirs = s.unit_at(P2, 1).id;
            assert!(!rushes(&s, &theirs), "the opponent's Units are not its");
        }

        #[test]
        fn r7774004_an_auras_attack_past_3_does_not_take_its_rush() {
            assert_an_auras_attack_does_not_count(false, SMALL);
        }

        #[test]
        fn r384_r5236000_transforms_a_friendly_unit_into_a_rush_token_once_a_turn() {
            let mut s = booted(false);
            let big = play(&mut s, BIG, 1);
            retire(&mut s, &big);
            let token = s.unit_at(P1, 1).id;
            assert_eq!(s.card(&token).def_id, RUSH_TOKEN);
            assert!(!s.card(&token).radiant);
            assert_eq!(durability_left(s.state(), s.card(super::super::ID)), Some(1));
            let mid = play(&mut s, MID, 2);
            s.expect_refused(|s| {
                s.activate(super::super::ID, json!({ "ability": "transform", "targets": [{ "pick": "instance", "instanceId": mid }] }))
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7774004_its_units_with_6_or_less_attack_have_rush() {
            let mut s = booted(true);
            let mid = play(&mut s, MID, 1);
            let big = play(&mut s, BIG, 2);
            assert!(rushes(&s, &mid));
            assert!(!rushes(&s, &big));
        }

        #[test]
        fn r7774004_an_auras_attack_past_6_does_not_take_its_rush() {
            assert_an_auras_attack_does_not_count(true, MID);
        }

        #[test]
        fn r384_transforms_into_a_radiant_rush_token() {
            let mut s = booted(true);
            let big = play(&mut s, BIG, 1);
            retire(&mut s, &big);
            let token = s.unit_at(P1, 1).id;
            assert_eq!(s.card(&token).def_id, RUSH_TOKEN);
            assert!(s.card(&token).radiant);
        }
    }
}
