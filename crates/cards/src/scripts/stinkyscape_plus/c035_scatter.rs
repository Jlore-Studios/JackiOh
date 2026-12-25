//! SPEC §8.12 S+ #35 Scatter (R1420; R3559000, R59, R63, R384, R482, R987, R1857003, R2521001, R3543000,
//! R5382015, R767000, R8853001). Flexible (R3543000) lets it take its Activate from the backrow; 1 use a turn base, 2
//! Radiant (R384, R1857003; labels, no param, R482). "All enemies" is every enemy Unit, then the hero
//! (`damage_all`, R59); each target rolls its own uniform amount just before its hit, as Flak does
//! (R2521001), Lucky and Luck applying (R987); a Unit Flying at its hit takes `damage2` instead and
//! rolls nothing (`keywordInstead`); a hero is never Flying, and a 0 is no hit (R63).

use jackioh_engine::effects::{DamageOdds, damage_all};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-035";

/// "Activate": 1 use a turn on the base face.
const USES: i32 = 1;
/// "Activate 2": 2 uses on the Radiant face.
const RADIANT_USES: i32 = 2;

const LEAST: i32 = 0;
const MOST: i32 = 2;
const RADIANT_LEAST_BEFORE_8853: i32 = 1;
const RADIANT_MOST_BEFORE_8853: i32 = 3;

const WEIGHT: i32 = 1;

fn odds(least: i32, most: i32) -> Vec<DamageOdds> {
    (least..=most)
        .map(|amount| DamageOdds {
            amount,
            weight: WEIGHT,
        })
        .collect()
}

fn scatter(uses: i32, least: i32, most: i32) -> Script {
    let activation = ActivationDecl {
        id: "scatter".into(),
        label: "Deal damage to all enemies".into(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let least = param_or(&*ctx, "least", least);
            let most = param_or(&*ctx, "most", most);
            // R987: the card's Lucky now plus its controller's Luck, as Flak reads it.
            let lucky = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me))
                + luck_of(&*ctx.state, ctx.controller);
            vec![damage_all(json_as(json!({
                "amount": least,
                "odds": odds(least, most.max(least)),
                "lucky": lucky,
                "side": "enemy",
                "heroes": true,
                "keywordInstead": { "keyword": KeywordKind::Flying, "amount": param(&*ctx, "damage2") },
            })))]
        }),
    };
    Script {
        activations: vec![activation],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: scatter(USES, LEAST, MOST),
        radiant: scatter(RADIANT_USES, LEAST, MOST),
    }
}

/// R767000 (#8853).
pub fn script_before_8853() -> CardScripts {
    CardScripts {
        base: scatter(USES, LEAST, MOST),
        radiant: scatter(RADIANT_USES, RADIANT_LEAST_BEFORE_8853, RADIANT_MOST_BEFORE_8853),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::subsystems::activate::activate_actions_for;
    use crate::testing::*;

    const TOUGH: &str = "stand-in (1) 0/40";
    const FLYING: &str = "stand-in (1) 0/40 Flying";

    const FLYER_DAMAGE: i32 = 8;
    const RADIANT_FLYER_DAMAGE: i32 = 10;
    const RADIANT_HEALTH: i32 = 12;
    const SEEDS: usize = 40;

    fn board(radiant: bool, seed: &str, p2: Value) -> Scenario {
        weapon_board(
            seed,
            json!({ "field": [card_spec(ID, radiant), FLYING] }),
            json!({ "field": p2 }),
        )
    }

    fn offers(s: &Scenario) -> usize {
        activate_actions_for(s.state(), P1, s.card(ID)).len()
    }

    /// Activates Scatter against p2's TOUGH, TOUGH and FLYING in lanes 1 to 3 and holds every hit to
    /// the rolls of a copy of the match rng: lanes 1, 2 then the hero each `least + rng.int(n)`, the flyer none.
    fn scatter_as_foreseen(radiant: bool, seed: &str, least: i32, most: i32, flyer: i32) -> Vec<i32> {
        let mut s = board(radiant, seed, json!([TOUGH, TOUGH, FLYING]));
        let (a, b, flying) = (s.unit_at(P2, 1).id, s.unit_at(P2, 2).id, s.unit_at(P2, 3).id);
        let own = s.unit_at(P1, 2).id;
        let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
        let span = most - least + 1;
        let rolls: Vec<i32> = (0..3).map(|_| least + rng.int(span)).collect();
        s.activate(ID, json!({}));
        assert_eq!(s.card(a.as_str()).damage, rolls[0], "lane 1 takes its own roll");
        assert_eq!(s.card(b.as_str()).damage, rolls[1], "lane 2 takes its own roll");
        assert_eq!(s.card(flying.as_str()).damage, flyer, "a Flying Unit takes the stated amount");
        assert_eq!(s.card(own.as_str()).damage, 0, "its own side is not an enemy");
        s.expect_health(P2, HERO_HEALTH - rolls[2]);
        s.expect_health(P1, HERO_HEALTH);
        assert_eq!(
            s.state().rng_cursor,
            rng.cursor(),
            "one draw for each Unit that is not Flying and one for the hero, no other"
        );
        rolls
    }

    mod base {
        use super::*;

        #[test]
        fn r3559000_rolls_0_to_2_for_each_enemy_and_deals_8_to_a_flyer() {
            let mut seen: IndexSet<i32> = IndexSet::new();
            let mut differed = false;
            for seed in 0..SEEDS {
                let rolls = scatter_as_foreseen(false, &format!("s035-base-{seed}"), LEAST, MOST, FLYER_DAMAGE);
                differed |= rolls[0] != rolls[1];
                seen.extend(rolls);
            }
            assert!(differed, "two enemies can take different amounts in one Activate");
            assert_eq!(seen, IndexSet::from([0, 1, 2]), "every amount from 0 to 2 comes up, none other");
        }

        #[test]
        fn r63_a_roll_of_0_is_no_hit() {
            for seed in 0..SEEDS {
                let mut s = board(false, &format!("s035-zero-{seed}"), json!([TOUGH]));
                let enemy = s.unit_at(P2, 1).id;
                s.activate(ID, json!({}));
                let dealt = s.card(enemy.as_str()).damage;
                let hits: Vec<(String, i32)> = crate::hits(s.last_events())
                    .into_iter()
                    .filter(|(target, _)| *target == enemy)
                    .collect();
                assert_eq!(hits.len(), usize::from(dealt > 0), "a hit only for an amount above 0");
            }
        }

        /// R987: Luck rolls each enemy's amount more times, the highest kept (R2521001). No card gives
        /// Luck since R3140000, so Feng Shui's kept v0.5.11r script lends it.
        #[test]
        fn r987_its_controllers_luck_rolls_each_amount_once_more_and_keeps_the_highest() {
            const FENG_SHUI: &str = "meditative-040"; // Feng Shui: "You have Luck 1" through v0.5.11r
            crate::under_kept(FENG_SHUI, crate::scripts::meditative::c040_feng_shui::script_v0_5_11o(), || {
                let mut s = weapon_board(
                    "s035-luck",
                    json!({ "field": [ID], "backrow": [FENG_SHUI] }),
                    json!({ "field": [TOUGH, TOUGH] }),
                );
                let (a, b) = (s.unit_at(P2, 1).id, s.unit_at(P2, 2).id);
                let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
                let span = MOST - LEAST + 1;
                let rolls: Vec<i32> = (0..3)
                    .map(|_| {
                        let first = LEAST + rng.int(span);
                        first.max(LEAST + rng.int(span))
                    })
                    .collect();
                s.activate(ID, json!({}));
                assert_eq!(s.card(a.as_str()).damage, rolls[0]);
                assert_eq!(s.card(b.as_str()).damage, rolls[1]);
                s.expect_health(P2, HERO_HEALTH - rolls[2]);
                assert_eq!(s.state().rng_cursor, rng.cursor(), "two draws for each enemy, no other");
            });
        }

        #[test]
        fn r384_it_activates_once_a_turn() {
            let mut s = board(false, "s035-once", json!([TOUGH]));
            assert_eq!(offers(&s), 1);
            s.activate(ID, json!({}));
            assert_eq!(offers(&s), 0);
            s.expect_refused(|s| s.activate(ID, json!({})));
            next_turn_of(&mut s, P1);
            assert_eq!(offers(&s), 1);
        }

        #[test]
        fn r3543000_played_into_the_backrow_it_still_activates() {
            let mut s = weapon_board(
                "s035-backrow",
                json!({ "hand": [ID], "mana": 10 }),
                json!({ "field": [TOUGH] }),
            );
            let enemy = s.unit_at(P2, 1).id;
            s.play(ID, json!({ "zone": 2, "row": "backrow" }));
            assert!(s.backrow(P1, 2).is_some_and(|card| card.def_id == ID), "it stands in the backrow");
            next_turn_of(&mut s, P1);
            s.activate(ID, json!({}));
            assert!(s.card(enemy.as_str()).damage <= MOST, "its roll landed on the enemy");
            assert_eq!(offers(&s), 0, "the one use is spent");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3559000_r8853001_rolls_0_to_2_for_each_enemy_and_deals_10_to_a_flyer() {
            let mut seen: IndexSet<i32> = IndexSet::new();
            for seed in 0..SEEDS {
                let rolls = scatter_as_foreseen(
                    true,
                    &format!("s035-radiant-{seed}"),
                    LEAST,
                    MOST,
                    RADIANT_FLYER_DAMAGE,
                );
                seen.extend(rolls);
            }
            assert_eq!(seen, IndexSet::from([0, 1, 2]), "every amount from 0 to 2 comes up, none other");
        }

        #[test]
        fn r767000_the_script_before_8853_rolls_1_to_3() {
            crate::under_kept_as(ID, script_before_8853(), crate::undeclared(&["least", "most"]), || {
                scatter_as_foreseen(
                    true,
                    "s035-kept",
                    RADIANT_LEAST_BEFORE_8853,
                    RADIANT_MOST_BEFORE_8853,
                    RADIANT_FLYER_DAMAGE,
                );
            });
        }

        #[test]
        fn r384_it_activates_twice_a_turn_and_no_third_time() {
            let mut s = board(true, "s035-twice", json!([TOUGH]));
            assert_eq!(offers(&s), 1);
            s.activate(ID, json!({}));
            assert_eq!(offers(&s), 1, "one use left");
            s.activate(ID, json!({}));
            assert_eq!(offers(&s), 0);
            s.expect_refused(|s| s.activate(ID, json!({})));
        }

        #[test]
        fn its_health_is_doubled() {
            let s = board(true, "s035-health", json!([]));
            let view = s.stats(ID);
            assert_eq!((view.attack, view.health), (0, RADIANT_HEALTH));
        }
    }
}
