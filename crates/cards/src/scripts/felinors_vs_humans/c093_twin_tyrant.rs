//! SPEC §8.14 FvH #93 Twin Tyrant (R5235000, R1, R60, R1860004, R1438, R987, R5251000, R3567005, R7203007,
//! R767000). The Cry hits two different standing enemy Units (R7203007), as `damage_random_enemies` draws
//! them (R60, R1860004); fewer stand, fewer are hit. The pair is one luck roll (R1438): Lucky 1 is catalog
//! data, read with `lucky_on` beside its controller's Luck (R987), keeping the pair that would destroy more,
//! the earlier draw on a tie (R5251000, as R3567005 ruled Snom Bunny's). With no luck it is one plain draw,
//! so both faces run one script. The pair is drawn as the list reaches it (`for_each_card`, Soul Shot's
//! shape), so a pause after the first hit resumes over the same pair.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-093";

const TARGETS: i32 = 2;
/// The enemy hero's name among the enemy Units' instance ids in the drawn pair.
const ENEMY_HERO: &str = "enemy-hero";

/// The enemies the Cry may hit, each with whether `amount` would destroy it.
fn enemies(ctx: &EffectContext<'_>, amount: i32, heroes: bool) -> Vec<(String, bool)> {
    let state: &GameState = &*ctx.state;
    let scope: BoardScope = json_as(json!({ "side": "enemy" }));
    let mut pool: Vec<(String, bool)> = cards_in_scope_aimed(ctx, &scope, TargetAim::Harm)
        .into_iter()
        .filter_map(|unit| {
            let view = unit_view(state, &unit);
            let standing =
                view.health > 0 && unit.marked_destroyed != Some(true) && unit.marked_exiled != Some(true);
            // R5251000: destroyed when Health and Armor are no more than the damage and no Divine Shield.
            let destroys = !has_keyword(&view.keywords, KeywordKind::DivineShield)
                && view.health + view.armor <= amount;
            standing.then(|| (unit.id.clone(), destroys))
        })
        .collect();
    if heroes {
        let hero = hero_of(state, opponent_of(ctx.controller));
        pool.push((ENEMY_HERO.to_string(), hero.health + hero.armor <= amount));
    }
    pool
}

/// R5251000: the two different enemies the Cry hits, in order drawn. One draw shuffles and takes two; Lucky X
/// (R987) draws X more and keeps the pair that would destroy more, the earlier on a tie (below 0, R5236020).
fn pair(ctx: &mut EffectContext<'_>, amount: i32, heroes: bool) -> Vec<String> {
    let targets = param_or(&*ctx, "targets", TARGETS).max(0) as usize;
    let pool = enemies(ctx, amount, heroes);
    let lucky = {
        let state: &GameState = &*ctx.state;
        ctx.live_self().map_or(0, |me| lucky_on(state, me)) + luck_of(state, ctx.controller)
    };
    let destroys: Vec<bool> = pool.iter().map(|(_, destroys)| *destroys).collect();
    let kills = |drawn: &[usize]| drawn.iter().filter(|index| destroys[**index]).count();
    let indices: Vec<usize> = (0..pool.len()).collect();
    let roll = |rng: &mut Rng| -> Vec<usize> { rng.shuffle(&indices).into_iter().take(targets).collect() };
    let drawn = ctx.rng.lucky(lucky, roll, |kept, next| {
        if kills(next.as_slice()) > kills(kept.as_slice()) {
            next
        } else {
            kept
        }
    });
    drawn.into_iter().map(|index| pool[index].0.clone()).collect()
}

fn twin_tyrant(heroes: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let amount = param(&*ctx, "damage");
            vec![for_each_card(ForEachCardArgs {
                cards: Arc::new(move |c: &mut EffectContext<'_>| -> Vec<String> { pair(c, amount, heroes) }),
                each: Arc::new(move |id: &str| {
                    let to = if id == ENEMY_HERO {
                        json!({ "of": "enemyHero" })
                    } else {
                        json!({ "of": "instance", "instanceId": id })
                    };
                    damage(json_as(json!({ "to": to, "amount": amount })))
                }),
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script: Lucky 1 is catalog data, which `pair` reads.
    CardScripts {
        base: twin_tyrant(false),
        radiant: twin_tyrant(false),
    }
}

pub fn script_before_7203() -> CardScripts {
    CardScripts {
        base: twin_tyrant(true),
        radiant: twin_tyrant(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, script_before_7203};

    const STURDY: &str = "stand-in (1) 1/20";
    const FRAIL: &str = "stand-in (1) 1/4";

    /// p1 plays Twin Tyrant (`lucky` more Lucky) into lane 1, facing `foes`.
    fn cast(radiant: bool, lucky: i32, foes: Value) -> Scenario {
        cast_seeded("fvh-93", radiant, lucky, foes)
    }

    /// `cast` in a game seeded `seed`.
    fn cast_seeded(seed: &str, radiant: bool, lucky: i32, foes: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "field": foes, "library": filler(4) },
        }));
        if lucky > 0 {
            crate::give_lucky(&mut s, ID, lucky);
        }
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    fn hits_both_once(radiant: bool, amount: i32) {
        let mut s = cast(radiant, 0, json!([STURDY, STURDY]));
        let mut hits = crate::hits(s.last_events());
        hits.sort();
        let mut expected = vec![(s.unit_at(P2, 1).id, amount), (s.unit_at(P2, 2).id, amount)];
        expected.sort();
        assert_eq!(hits, expected, "two different enemy Units, one hit each");
        assert_eq!(s.unit_at(P1, 1).def_id, ID);
        s.expect_health(P2, HERO_HEALTH);
    }

    /// R5251000: given Lucky 30 more, the roll keeps the pair that destroys both Frails.
    fn lucky_keeps_the_pair_that_destroys_more(radiant: bool) {
        let mut s = cast(radiant, 30, json!([FRAIL, FRAIL]));
        assert!(s.unit(P2, 1).is_none() && s.unit(P2, 2).is_none(), "both Frails were hit and destroyed");
        s.expect_health(P2, HERO_HEALTH);
        assert_eq!(crate::hits(s.last_events()).len(), 2, "two hits, no more");
    }

    fn hits_nothing_with_no_enemy_unit(radiant: bool) {
        let mut s = cast(radiant, 0, json!([]));
        assert!(crate::hits(s.last_events()).is_empty());
        s.expect_health(P2, HERO_HEALTH);
    }

    #[test]
    fn r60_r7203007_with_no_enemy_unit_standing_nothing_is_hit() {
        hits_nothing_with_no_enemy_unit(false);
    }

    /// R7203007: with one enemy Unit standing the pair is that one, hit once, and the hero is spared.
    fn lone_enemy_is_hit_once(radiant: bool, amount: i32) {
        let mut s = cast(radiant, 0, json!([STURDY]));
        assert_eq!(crate::hits(s.last_events()), vec![(s.unit_at(P2, 1).id, amount)]);
        s.expect_health(P2, HERO_HEALTH);
    }

    #[test]
    fn r60_r7203007_with_one_enemy_unit_standing_it_is_hit_once_for_4() {
        lone_enemy_is_hit_once(false, 4);
    }

    #[test]
    fn r60_r7203007_radiant_with_one_enemy_unit_standing_it_is_hit_once_for_8() {
        lone_enemy_is_hit_once(true, 8);
    }

    #[test]
    fn r767000_the_kept_script_hits_the_lone_enemy_hero() {
        crate::under_kept(ID, script_before_7203(), || {
            let mut s = cast(false, 0, json!([]));
            assert_eq!(crate::hits(s.last_events()), vec![("hero-p2".to_string(), 4)]);
            s.expect_health(P2, HERO_HEALTH - 4);
        });
    }

    /// The enemies each seed's Cry hits, in order, by face, facing three STURDY that no hit destroys.
    fn pairs_hit(radiant: bool) -> Vec<Vec<String>> {
        (0..8)
            .map(|n| {
                let s = cast_seeded(
                    &format!("fvh-93-tie-{n}"),
                    radiant,
                    0,
                    json!([STURDY, STURDY, STURDY]),
                );
                crate::hits(s.last_events())
                    .into_iter()
                    .map(|(id, _)| id)
                    .collect()
            })
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r60_r7203007_its_cry_hits_two_different_enemy_units_for_4() {
            hits_both_once(false, 4);
        }

        #[test]
        fn r5251000_given_lucky_it_keeps_the_pair_that_destroys_more() {
            lucky_keeps_the_pair_that_destroys_more(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r60_r7203007_its_cry_hits_two_different_enemy_units_for_8() {
            hits_both_once(true, 8);
        }

        #[test]
        fn r5251000_its_lucky_keeps_the_pair_that_destroys_more() {
            lucky_keeps_the_pair_that_destroys_more(true);
        }

        #[test]
        fn r60_r7203007_with_no_enemy_unit_standing_nothing_is_hit() {
            hits_nothing_with_no_enemy_unit(true);
        }

        /// R5251000: no pair destroys anything, so its Lucky 1 keeps its first draw, the pair the base face's
        /// one plain draw makes from the same seed.
        #[test]
        fn r5251000_on_a_tie_its_lucky_keeps_the_earlier_draw() {
            let plain = pairs_hit(false);
            let mut distinct = plain.clone();
            distinct.sort();
            distinct.dedup();
            assert!(distinct.len() > 1, "the seeds draw different pairs: {plain:?}");
            assert!(plain.iter().all(|pair| pair.len() == 2), "{plain:?}");
            assert_eq!(
                pairs_hit(true),
                plain,
                "the Radiant face keeps the first draw of each seed"
            );
        }
    }
}
