//! SPEC §8.16 VG #135 Journey Boots (R5865100, R384, R5236000, R5236002).
//! Three Activates, each once a turn (R384), sharing its Durability, one each a use (R5236000), spent out to
//! the graveyard (R5236002): a declared Unit, either side, gains Rush, Windfury or Frenzy for good (§10.4
//! layer 4). The Radiant face's Durability 6 is catalog data.

use jackioh_engine::effects::grant_keyword;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-135";

const USES: i32 = 1;
/// Each Activate's id, its keyword and its label.
const GRANTS: [(&str, &str, &str); 3] = [
    ("rush", "Rush", "Give a Unit Rush"),
    ("windfury", "Windfury", "Give a Unit Windfury"),
    ("frenzy", "Frenzy", "Give a Unit Frenzy"),
];

fn grant(id: &str, kind: &'static str, label: &str) -> ActivationDecl {
    ActivationDecl {
        id: id.to_string(),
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
    }
}

fn boots() -> Script {
    Script {
        activations: GRANTS.iter().map(|(id, kind, label)| grant(id, kind, label)).collect(),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: boots(),
        radiant: boots(),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;
    use jackioh_engine::prelude::durability_left;

    const BODY: &str = "stand-in (1) 4/4";

    fn boots(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [FILLER],
                "field": [BODY, BODY],
                "backrow": [{ "def": super::ID, "radiant": radiant, "faceUp": true }],
                "library": filler(8),
            },
            "p2": { "hand": [FILLER], "field": [BODY], "library": filler(8) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s
    }

    fn give<'a>(s: &'a mut Scenario, ability: &str, id: &str) -> &'a mut Scenario {
        s.activate(super::ID, json!({ "ability": ability, "targets": [{ "pick": "instance", "instanceId": id }] }))
    }

    fn has(s: &Scenario, id: &str, kind: KeywordKind) -> bool {
        s.stats(id).keywords.iter().any(|keyword| keyword.kind() == kind)
    }

    fn left(s: &Scenario) -> Option<i32> {
        durability_left(s.state(), s.card(super::ID))
    }

    mod base {
        use super::*;

        #[test]
        fn r384_each_activate_gives_its_keyword_once_a_turn_on_either_side() {
            let mut s = boots(false);
            let mine = s.unit_at(P1, 1).id;
            let theirs = s.unit_at(P2, 1).id;
            give(&mut s, "rush", &mine);
            give(&mut s, "windfury", &theirs);
            assert!(has(&s, &mine, KeywordKind::Rush));
            assert!(has(&s, &theirs, KeywordKind::Windfury));
            let other = s.unit_at(P1, 2).id;
            s.expect_refused(|s| give(s, "rush", &other));
        }

        #[test]
        fn r5236000_r5236002_three_uses_share_durability_3_and_it_goes_to_the_graveyard() {
            let mut s = boots(false);
            let mine = s.unit_at(P1, 1).id;
            give(&mut s, "rush", &mine);
            give(&mut s, "windfury", &mine);
            assert_eq!(left(&s), Some(1));
            give(&mut s, "frenzy", &mine);
            assert!(has(&s, &mine, KeywordKind::Frenzy));
            s.expect_in_zone(super::super::ID, "graveyard");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5236000_durability_6_outlasts_a_turn_of_all_three() {
            let mut s = boots(true);
            let mine = s.unit_at(P1, 1).id;
            for (ability, kind) in [
                ("rush", KeywordKind::Rush),
                ("windfury", KeywordKind::Windfury),
                ("frenzy", KeywordKind::Frenzy),
            ] {
                give(&mut s, ability, &mine);
                assert!(has(&s, &mine, kind));
            }
            assert_eq!(left(&s), Some(3));
            s.expect_in_zone(super::super::ID, "field");
        }
    }
}
