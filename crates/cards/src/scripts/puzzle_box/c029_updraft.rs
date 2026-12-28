//! SPEC §8.17 PB #29 Updraft (R81, R9983000).

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-029";

pub fn script() -> CardScripts {
    let base = Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))],
        cry: Some(hook(|ctx| {
            vec![
                grant_keyword(json_as(json!({ "target": { "of": "chosen" }, "keyword": { "kind": "Flying" } }))),
                draw(json_as(json!({ "count": param(&*ctx, "draw") }))),
            ]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn lifted(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "field": ["stand-in (1) 2/2"],
                "hand": [card_spec(ID, radiant), FILLER],
                "library": filler(3),
                "mana": 1,
            },
            "p2": { "field": ["stand-in (1) 0/9 Taunt"], "library": filler(2) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        let wall = s.unit_at(P2, 1);
        s.play(ID, pick::targets(pick::instance(&wall)));
        s
    }

    #[test]
    fn a_flying_taunt_holds_back_no_walker() {
        let mut s = lifted(false);
        assert_eq!(s.state().players[P1].hand.len(), 2);
        let (walker, wall) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
        assert!(has_keyword(&unit_view(s.state(), &wall).keywords, KeywordKind::Flying));
        s.attack(&walker, "hero");
        assert_eq!(s.state().players[P2].hero.health, HERO_HEALTH - 2);
    }

    #[test]
    fn radiant_draws_2() {
        assert_eq!(lifted(true).state().players[P1].hand.len(), 3);
    }
}
