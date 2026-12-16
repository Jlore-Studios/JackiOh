//! SPEC §8.16 VS #6.1 The True Wish (R6063100, R6063106, R987, R2200000, R2652001, R64, R129, R380).
//! Each die is a d`SIDES` (`roll_die`, as S #154 Dice of Doom's) at the card's Lucky and its caster's Luck
//! (R987); the dice are reported once, with the face that pays (R2652001). Each `SIDES` heals the caster's hero
//! `heal` (§6.3) and summons `permanents` random non-token Radiant permanents of the shipped sets (R380): a Unit,
//! a Field Spell, a Trap or a Field Trap, each where its type goes (a Trap face-down, R2200000, R64), one at a
//! time and drawn only while a zone fits (R129), the rest fizzling on a full board (R6063106). The base face
//! throws one die, the Radiant face two, each 12 paying out in full.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-006-1";

/// A d12; it pays only on its top face.
const SIDES: i32 = 12;
const DICE: usize = 1;
const RADIANT_DICE: usize = 2;

fn wish(dice: usize) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            // R987: the card's Lucky and its caster's Luck roll extra dice, the best kept.
            let lucky = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me))
                + luck_of(&*ctx.state, ctx.controller);
            let rolls: Vec<RollResult> = (0..dice)
                .map(|_| roll_die(ctx, SIDES, lucky, |face| face == SIDES))
                .collect();
            let wins = rolls.iter().filter(|roll| roll.kept_face() == SIDES).count();
            let heal_by = param(&*ctx, "heal");
            let permanents = param(&*ctx, "permanents");
            let mut effects = vec![report_die_hits(
                SIDES,
                rolls,
                RollHit {
                    from: SIDES,
                    to: SIDES,
                },
            )];
            for _ in 0..wins {
                effects.push(heal(json_as(
                    json!({ "target": { "of": "selfHero" }, "amount": heal_by }),
                )));
                for _ in 0..permanents {
                    effects.push(summon_random(json_as(json!({
                        "query": { "type": ["Unit", "Field Spell", "Trap", "Field Trap"] },
                        "radiant": true,
                    }))));
                }
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: wish(DICE),
        radiant: wish(RADIANT_DICE),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const STOCKPILE: &str = "core-005"; // Stockpile
    const HURT: i32 = 10;

    fn cast(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, STOCKPILE],
                "health": HURT,
                "library": crate::filler(4),
            },
            "p2": { "hand": [STOCKPILE], "library": crate::filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    /// The kept faces of the one report.
    fn kept(s: &Scenario) -> Vec<i32> {
        s.events()
            .iter()
            .find_map(|event| match event {
                GameEvent::Rolled { rolls, .. } => Some(rolls.iter().map(RollResult::kept_face).collect()),
                _ => None,
            })
            .expect("the Spell rolled")
    }

    /// Each card summoned, by its event, and whether it is Radiant where it still stands (`None` if gone).
    fn summoned(s: &Scenario) -> Vec<(String, Option<bool>)> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Summoned {
                    instance_id, def_id, ..
                } => Some((
                    def_id.clone(),
                    find_instance(s.state(), instance_id).map(|card| card.radiant),
                )),
                _ => None,
            })
            .collect()
    }

    fn twelves(s: &Scenario) -> usize {
        kept(s).into_iter().filter(|face| *face == 12).count()
    }

    mod base {
        use super::*;

        #[test]
        fn r6063106_a_12_heals_30_and_summons_5_random_radiant_permanents() {
            let seed = seed_where("true-wish-hit", |probe| twelves(&cast(false, probe)) == 1);
            let mut s = cast(false, &seed);
            s.expect_health(P1, HURT + 30);
            let landed = summoned(&s);
            assert_eq!(landed.len(), 5, "{landed:?}");
            for (def_id, radiant) in &landed {
                assert_ne!(*radiant, Some(false), "{def_id} is Radiant");
                let def = crate::card_def(def_id);
                assert!(!def.token, "{def_id} is no token");
                assert!(SHIPPED_SETS.contains(&def.set), "{def_id} ships");
                assert!(
                    matches!(
                        def.type_,
                        CardType::Unit | CardType::FieldSpell | CardType::Trap | CardType::FieldTrap
                    ),
                    "{def_id} is a permanent"
                );
            }
        }

        #[test]
        fn r6063106_any_other_face_does_nothing() {
            let seed = seed_where("true-wish-miss", |probe| twelves(&cast(false, probe)) == 0);
            let mut s = cast(false, &seed);
            s.expect_health(P1, HURT);
            assert!(summoned(&s).is_empty());
        }

        #[test]
        fn r987_it_throws_one_die_reported_with_its_paying_face() {
            let s = cast(false, "true-wish-dice");
            assert_eq!(kept(&s).len(), 1);
            let hits: Vec<Option<RollHit>> = s
                .events()
                .iter()
                .filter_map(|event| match event {
                    GameEvent::Rolled { hit, .. } => Some(*hit),
                    _ => None,
                })
                .collect();
            assert_eq!(hits, vec![Some(RollHit { from: 12, to: 12 })]);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063106_it_throws_two_dice() {
            let s = cast(true, "true-wish-dice");
            assert_eq!(kept(&s).len(), 2);
        }

        #[test]
        fn r6063106_each_12_pays_out_in_full() {
            let seed = seed_where("true-wish-both", |probe| twelves(&cast(true, probe)) == 2);
            let mut s = cast(true, &seed);
            s.expect_health(P1, HURT + 60);
            // Ten permanents: five Units fill the unit zones, the rest only where a backrow zone fits.
            let landed = summoned(&s);
            assert!(landed.len() >= 5 && landed.len() <= 10, "{landed:?}");
            assert!(landed.iter().all(|(_, radiant)| *radiant != Some(false)));
        }
    }
}
