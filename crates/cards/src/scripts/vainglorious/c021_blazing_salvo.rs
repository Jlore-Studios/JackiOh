//! SPEC §8.16 VG #21 Blazing Salvo (R5865100, R384, R4587000, R5236000).
//! Activate once a turn (R384) at a Unit of either side (R81): its keywords this turn (R4587000). Base
//! prints Durability 3, one spent a use (R5236000); Radiant has none, so it serves every turn.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-021";

const USES: i32 = 1;

fn face(radiant: bool) -> Script {
    let mut keywords = vec![json!({ "kind": "Frenzy" }), json!({ "kind": "First Strike" })];
    if radiant {
        keywords.push(json!({ "kind": "Windfury" }));
    }
    let mut target = TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }));
    target.required = Some(true);
    let salvo = ActivationDecl {
        id: "blazing-salvo".to_string(),
        label: if radiant {
            "Give a Unit Frenzy, First Strike and Windfury until end of turn".to_string()
        } else {
            "Give a Unit Frenzy and First Strike until end of turn".to_string()
        },
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![target],
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| {
            vec![buff_this_turn(json_as(json!({
                "target": { "of": "chosen" },
                "keywords": keywords.clone(),
            })))]
        }),
    };
    Script {
        activations: vec![salvo],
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
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::subsystems::durability_left;

    const BODY: &str = "stand-in (0) 2/2";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true, "lane": 1 }],
                "field": [{ "def": BODY, "lane": 1 }],
                "hand": [FILLER],
                "library": filler(10),
            },
            "p2": { "hand": [FILLER], "library": filler(10) },
        }))
    }

    fn kinds(s: &Scenario, id: &str) -> Vec<KeywordKind> {
        s.stats(id).keywords.iter().map(Keyword::kind).collect()
    }

    fn salvo<'a>(s: &'a mut Scenario, unit: &str) -> &'a mut Scenario {
        s.activate(ID, json!({ "targets": [{ "pick": "instance", "instanceId": unit }] }))
    }

    #[test]
    fn base_gives_frenzy_and_first_strike_until_end_of_turn_once_a_turn() {
        let mut s = board(false);
        let unit = s.unit_at(P1, 1).id;
        salvo(&mut s, &unit);
        let now = kinds(&s, &unit);
        assert!(now.contains(&KeywordKind::Frenzy) && now.contains(&KeywordKind::FirstStrike));
        assert!(!now.contains(&KeywordKind::Windfury));
        s.expect_refused(|s| salvo(s, &unit));
        s.end_turn();
        let later = kinds(&s, &unit);
        assert!(!later.contains(&KeywordKind::Frenzy) && !later.contains(&KeywordKind::FirstStrike));
    }

    #[test]
    fn r5236000_base_durability_3_lasts_three_uses() {
        let mut s = board(false);
        let unit = s.unit_at(P1, 1).id;
        for _ in 0..3 {
            s.expect_in_zone(ID, "field");
            salvo(&mut s, &unit);
            s.end_turn();
            s.end_turn();
        }
        assert_ne!(s.card(ID).zone.z(), ZoneName::Field, "spent after its third use");
    }

    #[test]
    fn radiant_adds_windfury_and_has_no_durability() {
        let mut s = board(true);
        let unit = s.unit_at(P1, 1).id;
        assert_eq!(durability_left(s.state(), s.card(ID)), None);
        for _ in 0..4 {
            salvo(&mut s, &unit);
            let now = kinds(&s, &unit);
            assert!(now.contains(&KeywordKind::Windfury) && now.contains(&KeywordKind::FirstStrike));
            assert!(now.contains(&KeywordKind::Frenzy));
            s.end_turn();
            let later = kinds(&s, &unit);
            for gone in [KeywordKind::Frenzy, KeywordKind::FirstStrike, KeywordKind::Windfury] {
                assert!(!later.contains(&gone), "{gone:?} ends with the turn (R4587000)");
            }
            s.end_turn();
        }
        s.expect_in_zone(ID, "field");
    }
}
