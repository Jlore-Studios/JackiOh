//! SPEC §8.14 FvH #91 KY's Log Exp of the FFT (R5235000, R348, R81, R59, R5256000, R1748003, R280, R5700005).
//! An X Spell. Damage is `ky_fft_damage(X)`, the `KY_FFT_DAMAGE` table of ⌊n·√log₂n⌋ worked out offline so no
//! float runs (FV3 E4), X clamped at `KY_FFT_MAX_POINTS`. One declared enemy, aimed Harm (R81), one `damage`;
//! with Cleave the Units beside it too (R2198003) when X is a power of 2 (1 = 2⁰), always on the Radiant face,
//! whose X is padded up to a power of 2, at least 2. Its `preview` is the damage at the mana its player holds.

use jackioh_engine::effects::{BoardScope, DamageEffectArgs, DamageFlagArgs, TargetSpec, adjacent_to_aimed};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-091";

/// The formula as both faces print it, the preview's label (R280: a substring of the face's text).
const FORMULA: &str = "X√(log₂X)";
const LEAST_X: i32 = 1;
const LEAST_PADDED: i32 = 2;

fn is_power_of_two(x: i32) -> bool {
    u32::try_from(x).is_ok_and(u32::is_power_of_two)
}

fn padded(x: i32) -> i32 {
    u32::try_from(x.max(LEAST_PADDED))
        .ok()
        .and_then(|n| i32::try_from(n.next_power_of_two()).ok())
        .map_or(KY_FFT_MAX_POINTS, |p| p.min(KY_FFT_MAX_POINTS))
}

fn points(x: i32, radiant: bool) -> i32 {
    if radiant { padded(x) } else { x }
}

fn hits(ctx: &EffectContext<'_>, x: i32, cleave: bool) -> Vec<Effect> {
    let amount = ky_fft_damage(x);
    if amount <= 0 {
        return Vec::new();
    }
    let chosen = TargetSpec::Chosen { index: None };
    let beside = if cleave {
        adjacent_to_aimed(ctx, &chosen, &BoardScope::default(), TargetAim::Harm)
    } else {
        Vec::new()
    };
    let hit = |to| damage(DamageEffectArgs { to, amount, flags: DamageFlagArgs::default() });
    let mut hits = vec![hit(chosen)];
    hits.extend(beside.into_iter().map(|unit| hit(TargetSpec::Instance { instance_id: unit.id })));
    hits
}

fn base_cry(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    hits(ctx, ctx.x, is_power_of_two(ctx.x))
}

fn radiant_cry(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    hits(ctx, padded(ctx.x), true)
}

fn every_enemy(amount: i32) -> Effect {
    damage_all(json_as(json!({ "side": "enemy", "amount": amount, "heroes": true })))
}

fn base_cry_before_5700(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let amount = ky_fft_damage(ctx.x);
    if amount > 0 && is_power_of_two(ctx.x) {
        return vec![every_enemy(amount)];
    }
    hits(ctx, ctx.x, false)
}

fn radiant_cry_before_5700(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let amount = ky_fft_damage(points(ctx.x, true));
    if amount <= 0 {
        return Vec::new();
    }
    vec![every_enemy(amount)]
}

/// R280, R5256000: the damage a play now would deal, X the mana its player holds (at least 1).
fn preview(radiant: bool) -> PreviewHook {
    condition_hook(move |ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        let x = unspent_mana_of(ctx.state, ctx.controller).max(LEAST_X);
        vec![PreviewValue {
            label: FORMULA.to_string(),
            value: ky_fft_damage(points(x, radiant)),
            display: None,
            ids: None,
        }]
    })
}

fn face(radiant: bool, targeted: bool, cry: fn(&mut EffectContext<'_>) -> Vec<Effect>) -> Script {
    let target = TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit", "hero"] }));
    Script {
        targets: if targeted { vec![TargetDecl { aim: Some(TargetAim::Harm), ..target }] } else { vec![] },
        cry: Some(hook(cry)),
        preview: Some(preview(radiant)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, true, base_cry),
        radiant: face(true, true, radiant_cry),
    }
}

pub fn script_before_5700() -> CardScripts {
    CardScripts {
        base: face(false, true, base_cry_before_5700),
        radiant: face(true, false, radiant_cry_before_5700),
    }
}

// FvH #91 KY's Log Exp of the FFT — SPEC §8.14 row 91 (R5256000, R348, R280, R59).
#[cfg(test)]
mod tests {
    use super::{FORMULA, ID, script_before_5700};
    use crate::testing::*;

    /// An enemy Unit that outlives every hit here.
    const WALL: &str = "stand-in (1) 0/40";

    /// p1 holds the Spell (`radiant` its face) with 10 mana; p2 has a WALL in lane 1.
    fn fft(seed: &str, radiant: bool) -> Scenario {
        weapon_board(
            seed,
            json!({ "hand": [{ "def": ID, "radiant": radiant }, FILLER], "mana": 10 }),
            json!({ "field": [WALL], "hand": [FILLER] }),
        )
    }

    fn at_hero(x: i32) -> Value {
        merged(pick::targets(pick::hero("p2")), json!({ "x": x }))
    }

    fn expect_every_enemy(s: &mut Scenario, wall: &str, amount: i32) {
        s.expect_health(P2, 30 - amount);
        s.expect_stats(wall, json!({ "health": 40 - amount }));
        assert_eq!(hits(s.last_events()).len(), 2);
    }

    fn cleaved(seed: &str, radiant: bool, x: i32) -> (Vec<i32>, i32) {
        let mut s = weapon_board(
            seed,
            json!({ "hand": [{ "def": ID, "radiant": radiant }, FILLER], "mana": 10 }),
            json!({ "field": [WALL, WALL, WALL, { "def": WALL, "lane": 5 }], "hand": [FILLER] }),
        );
        let walls: Vec<String> = [1, 2, 3, 5].map(|lane| s.unit_at(P2, lane).id).to_vec();
        s.play(ID, merged(pick::targets(pick::id(&walls[1])), json!({ "x": x })));
        let health = walls.iter().map(|wall| s.stats(wall.as_str()).health).collect();
        (health, s.state().players.p2.hero.health)
    }

    /// KY_FFT_MAX_POINTS: an X past 16 reads the table's last row, ⌊16·√4⌋ = 32, once on a WALL and once
    /// on each Unit beside it on the Radiant face (padded to 32, clamped to 16).
    fn clamps_at_16_points(radiant: bool) {
        let x = 20;
        let mut s = weapon_board(
            &format!("fvh091-clamp-{radiant}"),
            json!({ "hand": [{ "def": ID, "radiant": radiant }, FILLER], "mana": x }),
            json!({ "field": [WALL, WALL], "hand": [FILLER] }),
        );
        s.state_mut().players.p1.mana.current = x;
        let wall = s.unit_at(P2, 1).id;
        let beside = s.unit_at(P2, 2).id;
        s.play(ID, merged(pick::targets(pick::id(&wall)), json!({ "x": x })));
        assert_eq!(ky_fft_damage(KY_FFT_MAX_POINTS), 32);
        s.expect_stats(wall.as_str(), json!({ "health": 40 - 32 }));
        // 20 is no power of 2, so the base face has no Cleave; the Radiant face always does.
        let splash = if radiant { 32 } else { 0 };
        s.expect_stats(beside.as_str(), json!({ "health": 40 - splash }));
    }

    /// Spell Damage adds to each hit, the Cleave's too: X 2 is a power of 2 on both faces, ⌊2·√1⌋ = 2.
    fn spell_damage_adds_per_hit(radiant: bool) {
        let mut s = weapon_board(
            &format!("fvh091-spell-damage-{radiant}"),
            json!({ "hand": [{ "def": ID, "radiant": radiant }, FILLER], "field": [SPELL_DAMAGE], "mana": 10 }),
            json!({ "field": [WALL, WALL, WALL], "hand": [FILLER] }),
        );
        let walls: Vec<String> = [1, 2, 3].map(|lane| s.unit_at(P2, lane).id).to_vec();
        s.play(ID, merged(pick::targets(pick::id(&walls[1])), json!({ "x": 2 })));
        let hit = 40 - (2 + 1);
        let health: Vec<i32> = walls.iter().map(|wall| s.stats(wall.as_str()).health).collect();
        assert_eq!(health, vec![hit, hit, hit]);
    }

    /// Spell Damage +1, for its controller's Spells.
    const SPELL_DAMAGE: &str = "stand-in (1) 1/1 Spell Damage 1";

    #[test]
    fn declares_no_numbers() {
        assert!(crate::card_def(ID).params.is_none());
    }

    mod base {
        use super::*;

        #[test]
        fn r5256000_x_3_deals_3_to_the_chosen_enemy_alone() {
            let mut s = fft("fvh091-three", false);
            let wall = s.unit_at(P2, 1).id;
            s.play(ID, at_hero(3));
            s.expect_health(P2, 30 - ky_fft_damage(3));
            assert_eq!(ky_fft_damage(3), 3);
            s.expect_stats(wall.as_str(), json!({ "health": 40 }));
        }

        #[test]
        fn r5256000_a_chosen_unit_takes_it() {
            let mut s = fft("fvh091-unit", false);
            let wall = s.unit_at(P2, 1).id;
            s.play(ID, merged(pick::targets(pick::id(&wall)), json!({ "x": 6 })));
            s.expect_stats(wall.as_str(), json!({ "health": 40 - 9 }));
            s.expect_health(P2, 30);
        }

        #[test]
        fn r5700005_a_power_of_2_has_cleave_the_units_beside_the_pick_take_it_too() {
            for (x, amount) in [(2, 2), (4, 5), (8, 13)] {
                let hit = 40 - amount;
                assert_eq!(cleaved(&format!("fvh091-power-{x}"), false, x), (vec![hit, hit, hit, 40], 30));
            }
            assert_eq!(cleaved("fvh091-no-power", false, 6), (vec![40, 40 - 9, 40, 40], 30));
        }

        #[test]
        fn r5700005_a_power_of_2_on_the_hero_hits_the_hero_alone() {
            let mut s = fft("fvh091-power-hero", false);
            let wall = s.unit_at(P2, 1).id;
            s.play(ID, at_hero(4));
            s.expect_health(P2, 30 - 5);
            s.expect_stats(wall.as_str(), json!({ "health": 40 }));
            assert_eq!(hits(s.last_events()).len(), 1);
        }

        #[test]
        fn r5700005_r767000_the_kept_script_deals_a_power_of_2_to_every_enemy() {
            crate::under_kept(ID, script_before_5700(), || {
                for (x, amount) in [(2, 2), (4, 5), (8, 13)] {
                    let mut s = fft(&format!("fvh091-kept-power-{x}"), false);
                    let wall = s.unit_at(P2, 1).id;
                    s.play(ID, at_hero(x));
                    expect_every_enemy(&mut s, &wall, amount);
                    s.expect_health(P1, 30);
                }
                assert_eq!(cleaved("fvh091-kept-no-power", false, 6), (vec![40, 40 - 9, 40, 40], 30));
            });
        }

        #[test]
        fn an_x_past_16_deals_the_damage_at_16() {
            clamps_at_16_points(false);
        }

        #[test]
        fn spell_damage_adds_to_each_hit_the_cleave_s_too() {
            spell_damage_adds_per_hit(false);
        }

        #[test]
        fn r5256000_x_1_deals_0_so_nothing_is_hit() {
            let mut s = fft("fvh091-one", false);
            s.play(ID, at_hero(1));
            assert!(hits(s.last_events()).is_empty());
            s.expect_health(P2, 30);
        }

        #[test]
        fn r280_r5256000_the_preview_is_the_damage_at_the_mana_held() {
            for (mana, amount) in [(3, 3), (4, 5), (1, 0)] {
                let s = weapon_board(
                    &format!("fvh091-preview-{mana}"),
                    json!({ "hand": [ID, FILLER], "mana": mana }),
                    json!({ "hand": [FILLER] }),
                );
                let id = s.card(ID).id.clone();
                assert_eq!(preview_seen(&s, P1, &id), vec![(FORMULA.to_string(), amount, None)], "at {mana}");
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5256000_r5700005_x_rounds_up_to_a_power_of_2_at_least_2_and_hits_one_enemy_with_cleave() {
            for (x, amount) in [(1, 2), (3, 5), (5, 13), (8, 13)] {
                let hit = 40 - amount;
                assert_eq!(cleaved(&format!("fvh091-radiant-{x}"), true, x), (vec![hit, hit, hit, 40], 30));
                let mut s = fft(&format!("fvh091-radiant-hero-{x}"), true);
                let wall = s.unit_at(P2, 1).id;
                s.play(ID, at_hero(x));
                s.expect_health(P2, 30 - amount);
                s.expect_stats(wall.as_str(), json!({ "health": 40 }));
            }
        }

        #[test]
        fn r5700005_it_declares_one_enemy_and_the_kept_script_none_hitting_every_enemy() {
            let mut s = fft("fvh091-radiant-untargeted", true);
            s.expect_refused(|s| s.play(ID, json!({ "x": 3 })));
            crate::under_kept(ID, script_before_5700(), || {
                let mut s = fft("fvh091-radiant-kept", true);
                let wall = s.unit_at(P2, 1).id;
                s.play(ID, json!({ "x": 3 }));
                expect_every_enemy(&mut s, &wall, 5);
            });
        }

        #[test]
        fn an_x_past_16_deals_the_damage_at_16_with_cleave() {
            clamps_at_16_points(true);
        }

        #[test]
        fn spell_damage_adds_to_each_hit_the_cleave_s_too() {
            spell_damage_adds_per_hit(true);
        }

        #[test]
        fn r280_r5256000_the_preview_reads_the_padded_x() {
            let s = weapon_board(
                "fvh091-radiant-preview",
                json!({ "hand": [{ "def": ID, "radiant": true }, FILLER], "mana": 3 }),
                json!({ "hand": [FILLER] }),
            );
            let id = s.card(ID).id.clone();
            assert_eq!(preview_seen(&s, P1, &id), vec![(FORMULA.to_string(), 5, None)]);
        }
    }
}
