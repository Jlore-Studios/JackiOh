//! SPEC §8.16 VG #81.5 Mimicked Bloodreaver (R5865100, R1, R5865310, R384, R85).
//! Also R767000, R9131000 (Immutable by its script, not its text), R8817000 (a token's summoned X/X) and R9304000
//! (`fitting`: a zone takes only a Unit that fits).
//! A Field Spell token of #81. Cry: `summon_from_deaths`, a Unit of its controller's that died this game per
//! open zone, each death once, on its face (base: at random; Radiant: strongest first, +2/+2). Activate, once
//! a turn: 3 damage (Radiant 6) to any character, its controller healed by what it dealt (R85's Lifesteal).
//! Since #8566 its Cry also gives your hero `armor` Armor (3, Radiant 6; `with_hero_armor`, R8566003).
//! R9023000: how many deaths its Cry takes from shows in hand.

use jackioh_engine::effects::{SummonFromDeathsArgs, summon_from_deaths};
use jackioh_engine::prelude::*;

use super::c081_the_mimicked_otherworld::with_hero_armor;

pub const ID: &str = "vainglorious-081-5";

const ABILITY: &str = "drain";

fn drain() -> ActivationDecl {
    ActivationDecl {
        id: ABILITY.to_string(),
        label: "Deal damage. Lifesteal".to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Harm),
            ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit", "hero"] }))
        }],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(|ctx| {
            vec![damage(json_as(json!({
                "to": { "of": "chosen" },
                "amount": param(&*ctx, "damage"),
                "lifesteal": true,
            })))]
        }),
    }
}

fn preview(strongest: bool) -> PreviewHook {
    condition_hook(move |ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Hand {
            return vec![];
        }
        let label = if strongest {
            "the strongest friendly Units that died this game"
        } else {
            "random friendly Units that died this game"
        };
        let pool = dead_unit_pool(ctx.state, ctx.controller);
        vec![count_preview(label, count_of(pool.len()))]
    })
}

/// `fitting`: R9304000's fill, absent before issue #9304.
pub(crate) fn reaver(radiant: bool, fitting: Option<bool>) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            indestructible_is_immutable: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            let buff = radiant.then(|| param(&*ctx, "buff"));
            vec![summon_from_deaths(SummonFromDeathsArgs {
                strongest: radiant.then_some(true),
                buff: buff.map(|n| AttackHealth { attack: n, health: n }),
                fitting,
            })]
        })),
        activations: vec![drain()],
        preview: Some(preview(radiant)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: with_hero_armor(reaver(false, Some(true))),
        radiant: with_hero_armor(reaver(true, Some(true))),
    }
}

/// R767000, R8566003: through #8566 its Cry gave no Armor.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: reaver(false, None),
        radiant: reaver(true, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SMALL: &str = "stand-in (1) 1/1";
    const BIG: &str = "stand-in (1) 5/5";
    const TOUGH: &str = "stand-in (1) 0/40";

    /// P1's two Units die first, one by one, to Hit Job; the log is kept unasked (R5865969).
    fn board(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, HIT_JOB, HIT_JOB, FILLER],
                "field": [SMALL, BIG],
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "field": [TOUGH] },
        }));
        for lane in [1, 2] {
            let unit = s.unit_at(P1, lane).id;
            s.play(HIT_JOB, pick::targets(pick::id(&unit)));
            s.expect_in_zone(unit.as_str(), "graveyard");
        }
        s
    }

    #[test]
    fn r9131000_either_face_is_indestructible_and_so_immutable() {
        for radiant in [false, true] {
            let mut s = board(radiant, "vg-081-5-keywords");
            s.play(ID, json!({}));
            let keywords = jackioh_engine::layers::keywords_of(s.state(), s.card(ID));
            assert!(has_keyword(&keywords, KeywordKind::Indestructible));
            assert!(!has_keyword(&keywords, KeywordKind::Immutable), "R9131000: not printed");
            assert!(jackioh_engine::layers::is_immutable(s.state(), s.card(ID)));
        }
    }

    fn mine(s: &Scenario) -> Vec<CardInstance> {
        active_units_of(s.state(), P1).into_iter().cloned().collect()
    }

    /// Seven Units of P1's that died this game, in the recursion log, and an empty board.
    const DEAD: [&str; 7] = [
        "stand-in (1) 1/1",
        "stand-in (1) 2/2",
        "stand-in (1) 3/3",
        "stand-in (1) 4/4",
        "stand-in (1) 5/5",
        "stand-in (1) 6/6",
        "stand-in (1) 7/7",
    ];

    fn graveyard_of_seven(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": DEAD, "mana": 10 },
            "p2": { "hand": [FILLER] },
        }));
        let deaths = DEAD
            .iter()
            .map(|def_id| DeathRecord {
                def_id: (*def_id).to_string(),
                radiant: false,
                turn: 0,
                token_face: None,
            })
            .collect();
        s.state_mut().players.p1.recursion = Some(RecursionLog {
            deaths,
            ..RecursionLog::default()
        });
        s
    }

    /// The fill stops at the open unit zones: five of the seven, each a different death.
    fn fills_five_distinct(s: &Scenario) -> Vec<String> {
        let back: Vec<String> = mine(s).iter().map(|card| card.def_id.clone()).collect();
        assert_eq!(back.len() as i32, UNIT_ZONES, "one per unit zone, no more");
        let distinct: IndexSet<&String> = back.iter().collect();
        assert_eq!(distinct.len(), back.len(), "each death once");
        assert!(back.iter().all(|def| DEAD.contains(&def.as_str())));
        back
    }

    fn activate_drains(radiant: bool, amount: i32) {
        let mut s = board(radiant, "vg-081-5-drain");
        s.play(ID, json!({}));
        s.state_mut().players.p1.hero.health = 10;
        let tough = s.unit_at(P2, 1).id;
        s.activate(ID, json!({ "targets": pick::id(&tough) }));
        assert_eq!(s.card(&tough).damage, amount);
        assert_eq!(s.state().players.p1.hero.health, 10 + amount);
    }

    mod base {
        use super::*;

        #[test]
        fn its_cry_brings_back_the_units_that_died() {
            let mut s = board(false, "vg-081-5-cry");
            s.play(ID, json!({}));
            let mut back: Vec<String> = mine(&s).iter().map(|card| card.def_id.clone()).collect();
            back.sort();
            let mut want = vec![SMALL.to_string(), BIG.to_string()];
            want.sort();
            assert_eq!(back, want, "each death once");
            assert!(mine(&s).iter().all(|card| card.buffs.attack == 0));
        }

        #[test]
        fn its_cry_fills_only_the_open_unit_zones_and_picks_at_random() {
            let mut picks: IndexSet<Vec<String>> = IndexSet::new();
            for seed in 0..8 {
                let mut s = graveyard_of_seven(false, &format!("vg-081-5-random-{seed}"));
                s.play(ID, json!({}));
                picks.insert(fills_five_distinct(&s));
            }
            assert!(
                picks.len() > 1,
                "the base face draws its deaths at random: {picks:?}"
            );
        }

        #[test]
        fn its_activate_deals_3_with_lifesteal() {
            activate_drains(false, 3);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_cry_brings_back_the_strongest_first_with_2_2() {
            let mut s = board(true, "vg-081-5-rcry");
            s.play(ID, json!({}));
            let back = mine(&s);
            assert_eq!(back.len(), 2);
            assert_eq!(back[0].def_id, BIG, "the strongest takes the leftmost zone");
            assert!(
                back.iter()
                    .all(|card| card.buffs.attack == 2 && card.buffs.health == 2)
            );
        }

        #[test]
        fn its_cry_fills_the_open_zones_with_the_five_strongest() {
            let mut s = graveyard_of_seven(true, "vg-081-5-rstrongest");
            s.play(ID, json!({}));
            let back = fills_five_distinct(&s);
            assert_eq!(
                back,
                DEAD[2..]
                    .iter()
                    .rev()
                    .map(|def| def.to_string())
                    .collect::<Vec<_>>()
            );
        }

        #[test]
        fn its_activate_deals_6_with_lifesteal() {
            activate_drains(true, 6);
        }
    }

    /// TmackTroggasaur (a GIGA), Krul and Taka died; the Bloodreaver is played behind lane 1.
    fn after_a_giga_died(radiant: bool, seed: &str) -> Vec<(String, Vec<i32>)> {
        let mut s = graveyard_of_seven(radiant, seed);
        let log = s.state_mut().players.p1.recursion.as_mut().expect("the log");
        log.deaths.truncate(3);
        for (death, def_id) in log.deaths.iter_mut().zip([GIGA, KRUL, TAKA]) {
            death.def_id = def_id.to_string();
        }
        s.play(ID, json!({ "zone": 1 }));
        mine(&s)
            .iter()
            .map(|card| (card.def_id.clone(), jackioh_engine::giga::lanes_of(card)))
            .collect()
    }

    const GIGA: &str = "vainglorious-086";
    const KRUL: &str = "vainglorious-017";
    const TAKA: &str = "vainglorious-034";

    #[test]
    fn r9304000_a_dead_giga_comes_back_where_it_fits() {
        let back = after_a_giga_died(true, "vg-081-5-giga");
        let want = [(KRUL, vec![1]), (GIGA, vec![2, 3]), (TAKA, vec![4])];
        assert_eq!(back, want.map(|(def, lanes)| (def.to_string(), lanes)));
        for seed in 0..12 {
            let back = after_a_giga_died(false, &format!("vg-081-5-giga-{seed}"));
            assert_eq!(back.len(), 3, "seed {seed}: {back:?}");
        }
    }

    #[test]
    fn r9304000_r767000_the_kept_script_still_loses_the_giga() {
        under_kept(ID, crate::history::bloodreaver_before_9304(), || {
            let back = after_a_giga_died(true, "vg-081-5-giga");
            let want = [(KRUL, vec![2]), (TAKA, vec![3])];
            assert_eq!(back, want.map(|(def, lanes)| (def.to_string(), lanes)));
        });
    }

    #[test]
    fn r8566003_its_cry_gives_your_hero_3_armor_radiant_6() {
        use crate::scripts::vainglorious::c081_the_mimicked_otherworld::armor_from_cry;
        assert_eq!(armor_from_cry(super::ID, false, None), 3);
        assert_eq!(armor_from_cry(super::ID, true, None), 6);
        assert_eq!(
            armor_from_cry(super::ID, false, Some(super::script_before_balance_vg_ii())),
            0
        );
    }

    #[test]
    fn r8817000_a_dead_x_x_token_s_copy_keeps_its_x_x() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [card_spec(ID, radiant), HIT_JOB, HIT_JOB, FILLER],
                    "field": [BIG, xx_token(BREAD, 6)],
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "field": [TOUGH] },
            }));
            for lane in [1, 2] {
                let unit = s.unit_at(P1, lane).id;
                s.play(HIT_JOB, pick::targets(pick::id(&unit)));
            }
            s.play(ID, json!({}));
            let size = if radiant { (8, 8) } else { (6, 6) };
            assert_eq!(standing(&s, P1, BREAD), vec![size], "radiant {radiant}");
            if radiant {
                assert_eq!(mine(&s)[0].def_id, BREAD, "a 6/6 is stronger than a 5/5");
            }
        }
    }

    #[test]
    fn r9023000_in_hand_it_counts_the_deaths_its_cry_then_takes_from() {
        for (radiant, which) in [(false, "random"), (true, "the strongest")] {
            let shown = |n: usize| format!("{which} friendly Units that died this game {{{n}}}");
            let none = scenario(json!({ "p1": { "hand": [card_spec(ID, radiant)] }, "p2": idle() }));
            assert_eq!(braced_in_hand(&none, P1, ID), shown(0));
            let mut s = board(radiant, "vg-081-5-brace");
            assert_eq!(braced_in_hand(&s, P1, ID), shown(2));
            s.play(ID, json!({}));
            assert_eq!(mine(&s).len(), 2);
            assert_eq!(braced(&s, P1, ID), "", "its Cry has run");
        }
    }
}
