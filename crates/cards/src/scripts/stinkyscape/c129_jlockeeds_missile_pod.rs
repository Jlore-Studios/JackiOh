//! Stinkyscape #129 Jlockeed's Missile Pod (SPEC §8.10 row 129; §4.4, §10.4, R59, R60, R62, R63, R102,
//! R767000, R831013, R1086, R1852001, R1869000, R1878001, R1878002, R4285001, R4285002, R1175000, R5700001).
//! End of turn: its layered Attack then (§10.4), the Radiant face's doubled by its stats alone,
//! dealt by `damage_split` (R59, R60): one point at a time, each to a random enemy still standing, hero or
//! Unit, by the match rng; 0 or less deals nothing. The Embiggened Starship Piece, with no Equip, is lent by
//! its text to the card stamped embiggened. Equipped by a lent Equip (S #16, R1869000), its text runs on its
//! host and reads the host's Attack. Kept for replays: through v0.6.7k (`script_v0_6_7k`) one hit of Attack /
//! `divisor` rounded up (`damage_all`) to the hero and every enemy Unit, and Embiggened (2) a piece with
//! Equip, as Core #56's, leaving no piece when equipped; through v0.5.11r (`script_v0_5_11o`) the quotient
//! rounded down. Since #8341 the Embiggened card has
//! +`embiggenedAttack` Attack at layer 2 (§10.4, R8341010); R767000 keeps the piece alone.

use jackioh_engine::effects::damage_all;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-129";

/// R4285002, R8853001: either face's hits are its Attack.
const ATTACK_MULTIPLE: i32 = 1;
/// Through #8853 the Radiant face's were twice its Attack.
const RADIANT_ATTACK_MULTIPLE_BEFORE_8853: i32 = 2;

/// R4285001: the keyword holds only on a card stamped embiggened (R1878001).
fn embiggened_piece(args: HookArgs<'_>) -> Vec<Keyword> {
    if args.self_.embiggened == Some(true) {
        vec![Keyword::StarshipPiece]
    } else {
        Vec::new()
    }
}

/// R4285002: `multiple` x the Attack as the turn ends, each point a hit of 1 on a random enemy still
/// standing (`damage_split`).
fn split_barrage(ctx: &mut EffectContext<'_>, multiple: i32) -> Vec<Effect> {
    let Some(attack) = ctx.live_self().map(|me| unit_view(&*ctx.state, me).attack) else {
        return Vec::new();
    };
    let amount = attack.max(0) * multiple;
    if amount <= 0 {
        return Vec::new();
    }
    vec![damage_split(json_as(json!({ "amount": amount })))]
}

/// R8341010: the Embiggened card's +`embiggenedAttack` Attack, none once a Set stats replaced its stat line
/// (R3935000).
fn embiggened_attack(args: HookArgs<'_>) -> SetStat {
    if args.self_.embiggened != Some(true) || args.self_.stats_override.is_some() {
        return SetStat::default();
    }
    SetStat {
        attack: Some(param(&args, "embiggenedAttack")),
        max_health: None,
    }
}

fn split_pod(multiple: i32, attack: bool) -> Script {
    Script {
        end_of_turn: Some(hook(move |ctx| split_barrage(ctx, multiple))),
        conditional_keywords: Some(read_hook(embiggened_piece)),
        set_stat: attack.then(|| read_hook(embiggened_attack)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: split_pod(ATTACK_MULTIPLE, true),
        radiant: split_pod(ATTACK_MULTIPLE, true),
    }
}

/// R767000: the Radiant barrage before the Radiant pass (#8853).
pub fn script_before_8853() -> CardScripts {
    CardScripts {
        base: split_pod(ATTACK_MULTIPLE, true),
        radiant: split_pod(RADIANT_ATTACK_MULTIPLE_BEFORE_8853, true),
    }
}

pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: split_pod(ATTACK_MULTIPLE, false),
        radiant: split_pod(RADIANT_ATTACK_MULTIPLE_BEFORE_8853, false),
    }
}

/// R1878001: through v0.6.7k, Starship Piece and Equip, both only on a card stamped embiggened.
fn embiggened_piece_and_equip(args: HookArgs<'_>) -> Vec<Keyword> {
    if args.self_.embiggened == Some(true) {
        vec![Keyword::StarshipPiece, Keyword::Equip]
    } else {
        Vec::new()
    }
}

/// R1878002: Attack divided by `divisor`, rounded up (`round_up`; down through v0.5.11r), as the turn ends.
fn barrage(ctx: &mut EffectContext<'_>, round_up: bool) -> Vec<Effect> {
    let Some(attack) = ctx.live_self().map(|me| unit_view(&*ctx.state, me).attack) else {
        return Vec::new();
    };
    // The declared divisor floors at its `min`, 1 (R386). An Attack below 0 hits for 0, as it reads 0.
    let (attack, divisor) = (attack.max(0), param(&*ctx, "divisor"));
    let amount = attack / divisor + i32::from(round_up && attack % divisor > 0);
    vec![damage_all(json_as(json!({ "side": "enemy", "amount": amount, "heroes": true })))]
}

fn missile_pod(round_up: bool) -> CardScripts {
    let base = Script {
        end_of_turn: Some(hook(move |ctx| barrage(ctx, round_up))),
        conditional_keywords: Some(read_hook(embiggened_piece_and_equip)),
        ..Script::default()
    };
    // One script: the Radiant divisor 3 was catalog data.
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

/// R767000, R4285002: v0.5.11r-v0.6.7k: Attack / `divisor` rounded up to every enemy, Embiggened with Equip
/// too.
pub fn script_v0_6_7k() -> CardScripts {
    missile_pod(true)
}

/// R767000: through v0.5.11r the quotient rounded down (R1878002).
pub fn script_v0_5_11o() -> CardScripts {
    missile_pod(false)
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{
        ATTACK_MULTIPLE, ID, RADIANT_ATTACK_MULTIPLE_BEFORE_8853, script_before_8853, script_before_balance_vi, script_v0_5_11o, script_v0_6_7k,
    };

    const POD: &str = "stinkyscape-129";
    const BIG: &str = "stand-in (1) 20/20 R40/40";

    fn standing_against(radiant: bool, enemy: &str) -> Scenario {
        scenario(json!({
            "seed": "missile-pod",
            "p1": { "hand": [FILLER], "field": [{ "def": POD, "lane": 1, "radiant": radiant }], "library": filler(6) },
            "p2": {
                "hand": [FILLER],
                "field": [{ "def": enemy, "lane": 2 }, { "def": enemy, "lane": 4 }],
                "library": filler(6),
            },
        }))
    }

    fn standing(radiant: bool) -> Scenario {
        standing_against(radiant, VANILLA)
    }

    fn hits(s: &Scenario) -> Vec<(String, i32)> {
        collect_events!(s.last_events(), GameEvent::Damage { target_id, amount, .. } => (target_id.clone(), *amount))
    }

    fn pod(s: &Scenario) -> String {
        s.unit(P1, 1).expect("the Pod").id
    }

    /// The enemy hero and Units' ids: every split hit lands on one of them.
    fn enemies(s: &Scenario) -> Vec<String> {
        let mut out: Vec<String> =
            (1..=UNIT_ZONES).filter_map(|lane| s.unit(P2, lane)).map(|unit| unit.id).collect();
        out.push("hero-p2".to_string());
        out
    }

    /// R4285002: the hits of a Pod of `attack` Attack on `radiant`'s face: one point each, `multiple` times
    /// its Attack, each on an enemy.
    fn splits(radiant: bool, attack: i32, multiple: i32) {
        let mut s = standing_against(radiant, BIG);
        let id = pod(&s);
        let printed = s.stats(id.as_str()).attack;
        s.card_mut(id.as_str()).buffs.attack = attack - printed;
        assert_eq!(s.stats(id.as_str()).attack, attack);
        let targets = enemies(&s);
        s.end_turn();
        let hits = hits(&s);
        assert_eq!(hits.len() as i32, attack * multiple, "{hits:?}");
        assert!(hits.iter().all(|hit| hit.1 == 1), "{hits:?}");
        assert!(hits.iter().all(|hit| targets.contains(&hit.0)), "{hits:?}");
        let to_hero = hits.iter().filter(|hit| hit.0 == "hero-p2").count() as i32;
        s.expect_health(P2, 30 - to_hero);
        s.expect_health(P1, 30);
    }

    fn played_embiggened(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "missile-pod-embiggened",
            "p1": { "hand": [card_spec(POD, radiant), FILLER], "library": filler(6), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        s.play(POD, json!({ "zone": 1, "embiggen": true }));
        s
    }

    #[test]
    fn r8341010_embiggened_it_has_2_more_attack_radiant_4() {
        for (radiant, printed, more) in [(false, 2, 2), (true, 4, 4)] {
            let s = played_embiggened(radiant);
            let id = pod(&s);
            assert_eq!(s.stats(id.as_str()).attack, printed + more, "radiant {radiant}");
            assert!(s.stats(id.as_str()).keywords.contains(&Keyword::StarshipPiece));
        }
    }

    #[test]
    fn r8341010_played_plain_it_keeps_its_printed_attack() {
        let mut s = scenario(json!({
            "p1": { "hand": [POD, FILLER], "library": filler(6), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        s.play(POD, json!({ "zone": 1 }));
        assert_eq!(s.stats(pod(&s).as_str()).attack, 2);
    }

    #[test]
    fn r767000_kept_before_balance_vi_embiggened_it_keeps_its_printed_attack() {
        crate::under_kept(ID, script_before_balance_vi(), || {
            let s = played_embiggened(false);
            assert_eq!(s.stats(pod(&s).as_str()).attack, 2);
        });
    }

    /// R1086: equipped by an Equip given it, its text runs on its host and reads the host's Attack.
    #[test]
    fn r1086_equipped_it_splits_its_hosts_attack() {
        let mut s = scenario(json!({
            "seed": "missile-pod-equipped",
            "p1": { "hand": [POD, FILLER], "field": [{ "def": VANILLA, "lane": 1 }], "library": filler(6), "mana": 10 },
            "p2": { "hand": [FILLER], "field": [{ "def": BIG, "lane": 2 }], "library": filler(6) },
        }));
        let host = s.unit(P1, 1).expect("the host").id;
        crate::give_equip(&mut s, POD);
        s.play(POD, json!({ "zone": 1, "equip": true, "embiggen": false }));
        assert_eq!(s.unit(P1, 1).expect("the fused host").id, host);
        let attack = s.stats(host.as_str()).attack;
        s.end_turn();
        let hits = hits(&s);
        assert_eq!(hits.len() as i32, attack * ATTACK_MULTIPLE, "{hits:?}");
    }

    #[test]
    fn r4285002_end_of_turn_splits_its_attack_one_point_at_a_time_among_enemies() {
        splits(false, 2, ATTACK_MULTIPLE);
        splits(false, 5, ATTACK_MULTIPLE);
    }

    #[test]
    fn r4285002_r8853001_radiant_end_of_turn_splits_its_attack_once_among_enemies() {
        splits(true, 4, ATTACK_MULTIPLE);
        splits(true, 1, ATTACK_MULTIPLE);
    }

    #[test]
    fn r767000_the_script_before_8853_splits_a_radiant_one_s_attack_twice() {
        crate::under_kept(POD, script_before_8853(), || splits(true, 4, RADIANT_ATTACK_MULTIPLE_BEFORE_8853));
    }

    #[test]
    fn r4285002_the_split_draws_its_targets_from_the_match_rng() {
        // The same seed lands the same hits, and some seed lands them otherwise (R60).
        let landed = |seed: &str| {
            let mut s = scenario(json!({
                "seed": seed,
                "p1": { "hand": [FILLER], "field": [{ "def": POD, "lane": 1 }], "library": filler(6) },
                "p2": { "hand": [FILLER], "field": [{ "def": BIG, "lane": 2 }, { "def": BIG, "lane": 4 }], "library": filler(6) },
            }));
            let id = pod(&s);
            s.card_mut(id.as_str()).buffs.attack = 6;
            s.end_turn();
            hits(&s)
                .into_iter()
                .map(|hit| if hit.0 == "hero-p2" { "hero".to_string() } else { "unit".to_string() })
                .collect::<Vec<_>>()
        };
        assert_eq!(landed("pod-rng-a"), landed("pod-rng-a"));
        let first = landed("pod-rng-a");
        assert!(
            (0..64).any(|n| landed(&format!("pod-rng-{n}")) != first),
            "the hits never move with the seed"
        );
    }

    #[test]
    fn r63_r4285002_at_0_attack_nothing_is_hit() {
        for radiant in [false, true] {
            let mut s = standing(radiant);
            let id = pod(&s);
            let printed = s.stats(id.as_str()).attack;
            s.card_mut(id.as_str()).buffs.attack = -printed - 1;
            assert_eq!(s.stats(id.as_str()).attack, 0);
            s.end_turn();
            assert_eq!(hits(&s), Vec::<(String, i32)>::new());
            s.expect_health(P2, 30);
        }
    }

    #[test]
    fn r5700001_its_stats_are_2_2_and_radiant_4_4_and_it_embiggens_at_2() {
        let mut s = standing(false);
        s.expect_stats(pod(&s).as_str(), json!({ "attack": 2, "health": 2 }));
        let mut s = standing(true);
        s.expect_stats(pod(&s).as_str(), json!({ "attack": 4, "health": 4 }));
        assert_eq!(
            crate::card_def(POD).cost,
            CardCost::Embiggen { base: 1, embiggen: 2 }
        );
    }

    #[test]
    fn r4285001_embiggened_it_is_a_starship_piece_without_equip_and_at_1_neither() {
        for radiant in [false, true] {
            for embiggened in [true, false] {
                let mut s = scenario(json!({
                    "p1": { "hand": [card_spec(POD, radiant), FILLER], "library": filler(6), "mana": 10 },
                    "p2": { "hand": [FILLER], "library": filler(6) },
                }));
                s.play(POD, json!({ "zone": 1, "embiggen": embiggened }));
                let keywords = s.stats(pod(&s).as_str()).keywords;
                assert_eq!(has_keyword(&keywords, KeywordKind::StarshipPiece), embiggened, "radiant {radiant}");
                assert!(!has_keyword(&keywords, KeywordKind::Equip), "radiant {radiant}");
            }
        }
    }

    #[test]
    fn r4285001_no_equip_play_is_offered_embiggened_or_not() {
        let mut s = scenario(json!({
            "p1": {
                "hand": [POD, FILLER],
                "field": [{ "def": VANILLA, "lane": 1 }],
                "library": filler(6),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        s.expect_refused(|s| s.play(POD, json!({ "zone": 1, "equip": true, "embiggen": false })));
        s.expect_refused(|s| s.play(POD, json!({ "zone": 1, "equip": true, "embiggen": true })));
    }

    /// R767000: through v0.6.7k: a 1/1 (Radiant 2/2) hitting for Attack / `divisor` rounded up to every
    /// enemy, Embiggened (2) a piece with Equip.
    mod v0_6_7k {
        use super::*;

        fn kept<T>(run: impl FnOnce() -> T) -> T {
            crate::under_kept_as(
                ID,
                script_v0_6_7k(),
                |def| {
                    def.params = serde_json::from_value(json!([
                        { "key": "divisor", "base": 4, "radiant": 3, "better": "down", "step": 1, "min": 1 }
                    ]))
                    .expect("the v0.6.7k params");
                    def.cost = CardCost::Embiggen { base: 1, embiggen: 2 };
                    def.base.attack = Some(1);
                    def.base.health = Some(1);
                    def.radiant.attack = Some(2);
                    def.radiant.health = Some(2);
                },
                run,
            )
        }

        #[test]
        fn r1878002_r767000_at_1_attack_its_quarter_rounded_up_is_1_so_each_enemy_takes_1() {
            kept(|| {
                let mut s = standing(false);
                s.end_turn();
                let hits = hits(&s);
                assert_eq!(hits.iter().map(|hit| hit.1).collect::<Vec<_>>(), vec![1, 1, 1], "{hits:?}");
                assert_eq!(hits.last().map(|hit| hit.0.as_str()), Some("hero-p2"));
                s.expect_health(P2, 29);
            });
        }

        #[test]
        fn r1878002_r767000_at_5_attack_its_quarter_rounded_up_is_2() {
            kept(|| {
                let mut s = standing(false);
                let id = pod(&s);
                s.card_mut(id.as_str()).buffs.attack = 4;
                s.end_turn();
                let hits = hits(&s);
                assert_eq!(hits.iter().map(|hit| hit.1).collect::<Vec<_>>(), vec![2, 2, 2], "{hits:?}");
                s.expect_health(P2, 28);
            });
        }

        #[test]
        fn r767000_radiant_2_attack_divided_by_3_rounded_up_hits_each_enemy_for_1() {
            kept(|| {
                let mut s = standing(true);
                s.end_turn();
                let hits = hits(&s);
                assert_eq!(hits.iter().map(|hit| hit.1).collect::<Vec<_>>(), vec![1, 1, 1], "{hits:?}");
            });
        }

        #[test]
        fn r1878001_r767000_played_at_2_it_was_a_starship_piece_with_equip_and_at_1_neither() {
            kept(|| {
                for radiant in [false, true] {
                    for (embiggened, lent) in [(true, true), (false, false)] {
                        let mut s = scenario(json!({
                            "p1": { "hand": [card_spec(POD, radiant), FILLER], "library": filler(6), "mana": 10 },
                            "p2": { "hand": [FILLER], "library": filler(6) },
                        }));
                        s.play(POD, json!({ "zone": 1, "embiggen": embiggened }));
                        let keywords = s.stats(pod(&s).as_str()).keywords;
                        assert_eq!(has_keyword(&keywords, KeywordKind::StarshipPiece), lent, "radiant {radiant}");
                        assert_eq!(has_keyword(&keywords, KeywordKind::Equip), lent, "radiant {radiant}");
                    }
                }
            });
        }

        #[test]
        fn r1878002_r1852001_r767000_equipped_at_2_it_ran_on_its_host_reading_the_hosts_attack() {
            kept(|| {
                let mut s = scenario(json!({
                    "seed": "missile-pod-equip",
                    "p1": {
                        "hand": [POD, FILLER],
                        "field": [{ "def": VANILLA, "lane": 1 }],
                        "library": filler(6),
                        "mana": 10,
                    },
                    "p2": { "hand": [FILLER], "field": [{ "def": VANILLA, "lane": 2 }], "library": filler(6) },
                }));
                let host = s.unit(P1, 1).expect("the host").id;
                s.expect_refused(|s| s.play(POD, json!({ "zone": 1, "equip": true, "embiggen": false })));
                s.play(POD, json!({ "zone": 1, "equip": true, "embiggen": true }));
                // The host keeps its zone and takes the Pod's 1/1: 5/5, no Starship Piece (R1852001).
                assert_eq!(s.unit(P1, 1).expect("the fused host").id, host);
                s.expect_stats(host.as_str(), json!({ "attack": 5, "health": 5 }));
                assert!(!has_keyword(&s.stats(host.as_str()).keywords, KeywordKind::StarshipPiece));
                s.end_turn();
                // The host's 5 Attack ÷ 4, rounded up, is 2.
                s.expect_health(P2, 28);
            });
        }

        /// R767000: through v0.5.11r the quotient was rounded down.
        #[test]
        fn r1878002_r767000_the_kept_script_rounds_down_so_a_1_attack_pod_hits_nothing_and_a_5_attack_one_for_1() {
            crate::under_kept_as(
                ID,
                script_v0_5_11o(),
                |def| {
                    def.params = serde_json::from_value(json!([
                        { "key": "divisor", "base": 4, "radiant": 3, "better": "down", "step": 1, "min": 1 }
                    ]))
                    .expect("the v0.5.11r params");
                    def.base.attack = Some(1);
                    def.base.health = Some(1);
                },
                || {
                    let mut s = standing(false);
                    s.end_turn();
                    assert_eq!(hits(&s), Vec::<(String, i32)>::new());
                    s.expect_health(P2, 30);

                    let mut s = standing(false);
                    let id = pod(&s);
                    s.card_mut(id.as_str()).buffs.attack = 4;
                    s.end_turn();
                    let hits = hits(&s);
                    assert_eq!(hits.iter().map(|hit| hit.1).collect::<Vec<_>>(), vec![1, 1, 1], "{hits:?}");
                },
            );
        }
    }
}
