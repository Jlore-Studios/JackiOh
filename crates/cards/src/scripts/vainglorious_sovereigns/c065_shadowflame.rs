//! SPEC §8.16 VS #65 Shadowflame (R6063100, R6063101, R703, §6.3).
//! Its own text's Tribute, Carnivorous Cube's shape (Core #22): one Unit of the caster's, declared as the play
//! is made and required (R703: with none the Spell is not offered). As it resolves the Unit's Attack is read,
//! the Unit is sacrificed (§6.3, past Indestructible) and that much damage is dealt to every enemy Unit at
//! once (`damage_all`); the Radiant face's reaches the enemy hero too (R6063101).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-065";

/// R6063101: a Tribute pick in the play, its own text's, so no §6.3 Tribute cost (`amount`) is declared.
fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl {
        required: Some(true),
        ..TargetDecl::tribute(1, 1, json!({ "side": "ally", "of": ["unit"] }))
    }]
}

fn shadowflame(heroes: bool) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |ctx| {
            let Some(unit) = instance_of(ctx, &TargetSpec::Chosen { index: None }) else {
                return vec![]; // R90: the Unit is gone
            };
            if unit.controller != ctx.controller || !in_units_row_or_standing(&*ctx.state, &unit) {
                return vec![];
            }
            // R6063101: read before the sacrifice, which the effects apply in order.
            let attack = unit_view(&*ctx.state, &unit).attack.max(0);
            let mut sweep = json!({ "amount": attack, "side": "enemy" });
            if heroes {
                sweep["heroes"] = json!(true);
            }
            vec![
                sacrifice(json_as(json!({ "target": { "of": "chosen" } }))),
                damage_all(json_as(sweep)),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: shadowflame(false),
        radiant: shadowflame(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const STOCKPILE: &str = "core-005"; // Stockpile
    const FUEL: &str = "stand-in (1) 5/2";
    const ENEMY: &str = "stand-in (1) 2/9";

    fn cast(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, STOCKPILE],
                "field": [FUEL],
                "library": crate::filler(4),
            },
            "p2": { "field": [ENEMY, ENEMY], "hand": [STOCKPILE], "library": crate::filler(4) },
        }));
        let fuel = s.unit_at(P1, 1).id;
        s.play(ID, pick::targets(pick::id(&fuel)));
        s
    }

    fn damage_on(s: &Scenario, lane: i32) -> i32 {
        s.unit_at(P2, lane).damage
    }

    #[test]
    fn r6063101_with_no_unit_of_yours_it_is_not_offered() {
        let s = scenario(json!({
            "p1": { "hand": [ID, STOCKPILE], "library": crate::filler(4) },
            "p2": { "field": [ENEMY], "hand": [STOCKPILE], "library": crate::filler(4) },
        }));
        assert!(!s.can_play(ID));
    }

    #[test]
    fn r6063101_an_enemy_unit_is_no_tribute() {
        let s = scenario(json!({
            "p1": { "hand": [ID, STOCKPILE], "field": [FUEL], "library": crate::filler(4) },
            "p2": { "field": [ENEMY], "hand": [STOCKPILE], "library": crate::filler(4) },
        }));
        let enemy = s.unit_at(P2, 1).id;
        let offered = pick::instance_ids(&s.play_targets(ID));
        assert!(!offered.contains(&enemy), "{offered:?}");
        assert!(offered.contains(&s.unit_at(P1, 1).id));
    }

    mod base {
        use super::*;

        #[test]
        fn r6063101_the_tributed_units_attack_hits_every_enemy_unit() {
            let mut s = cast(false);
            assert!(s.unit(P1, 1).is_none(), "the Unit was tributed");
            assert_eq!(
                s.pile(P1, "graveyard")
                    .iter()
                    .filter(|card| card.def_id == FUEL)
                    .count(),
                1
            );
            assert_eq!((damage_on(&s, 1), damage_on(&s, 2)), (5, 5));
            s.expect_health(P2, HERO_HEALTH);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063101_it_hits_every_enemy_the_hero_too() {
            let mut s = cast(true);
            assert_eq!((damage_on(&s, 1), damage_on(&s, 2)), (5, 5));
            s.expect_health(P2, HERO_HEALTH - 5);
        }
    }
}
