//! Meditative+ #24 Bob, Wisconsin's Strongest Soldier (SPEC §8.9 row 24, §7, §10.6, R1185003, R1185004,
//! R1174000, R81, R703, R596, R1242, R13).
//! Modes declared in play (R81, R703, R1185004); Radiant does all four in order (R113). 1. freeze_all
//! (§6.3, R1174000). 2. take_to_hand, Coins to the opponent (R1185003, R78). 3. Discover a Unit (R380,
//! R387). 4. Draw and fillWithCopies (R596, R1242).
//! R1: a Cry. R747: the declared enemy Unit goes to your hand as yours. R11: a token taken ceases to exist.
//! Since #8341 the Freeze lasts `FREEZE_TURNS` of each Unit's controller's turns (R8341003) and the drawn
//! card is Buffed before its copies are made (R8341004); R767000 keeps the old faces. A Unit it Froze that
//! changes sides stays Frozen for two of its new controller's turns (R9243000).

use jackioh_engine::prelude::*;

pub const ID: &str = "meditativeplus-024";

const FREEZE: &str = "freeze";
const TAKE: &str = "take";
const DISCOVER: &str = "discover";
const COPIES: &str = "copies";

const PICKED: &str = "picked";
const OFFERED: i32 = 3;
const COIN: &str = "core-t-coin";
/// R8341003: "for two turns", a printed number (R1748003).
const FREEZE_TURNS: i32 = 2;
/// R8341004: "Buff it once".
const DRAWN_BUFFS: i32 = 1;

fn modes() -> Vec<ModeDecl> {
    vec![ModeDecl {
        kind: PromptKind::Mode,
        options: [FREEZE, TAKE, DISCOVER, COPIES].iter().map(|mode| mode.to_string()).collect(),
    }]
}

fn an_enemy_unit() -> TargetDecl {
    TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))
}

fn freeze_enemies(ctx: &EffectContext<'_>, vi: bool) -> Vec<Effect> {
    if !vi {
        return vec![freeze_all(json_as(json!({ "side": "enemy" })))];
    }
    vec![freeze_all_for(json_as(json!({ "side": "enemy", "turns": param_or(ctx, "turns", FREEZE_TURNS) })))]
}

fn take_and_pay(ctx: &EffectContext<'_>) -> Vec<Effect> {
    let declared = ctx
        .targets
        .iter()
        .any(|selection| matches!(selection, Selection::Instance { .. }));
    if !declared {
        return vec![];
    }
    let mut out = vec![take_to_hand(json_as(json!({ "target": { "of": "chosen" } })))];
    for _ in 0..param(ctx, "coins").max(0) {
        out.push(add_to_hand(json_as(json!({ "defId": COIN, "player": "enemy" }))));
    }
    out
}

fn discover_a_unit() -> Vec<Effect> {
    vec![discover_from_catalog(json_as(json!({
        "step": PICKED,
        "count": OFFERED,
        "query": { "type": "Unit" },
        "prompt": "Discover a Unit. Make it Radiant",
    })))]
}

fn draw_and_copy(vi: bool) -> Vec<Effect> {
    let upgrades = if vi { DRAWN_BUFFS } else { 0 };
    vec![draw_priced(json_as(json!({ "fillWithCopies": true, "upgrades": upgrades })))]
}

fn add_the_pick() -> Hook {
    hook(|ctx| {
        let Some(picked) = chosen_options(ctx).into_iter().next() else {
            return vec![];
        };
        vec![add_to_hand(json_as(json!({ "defId": picked, "radiant": true })))]
    })
}

pub fn script() -> CardScripts {
    bob(true)
}

pub fn script_before_balance_vi() -> CardScripts {
    bob(false)
}

fn bob(vi: bool) -> CardScripts {
    let base = Script {
        modes: modes(),
        targets: vec![TargetDecl {
            for_modes: Some(vec![TAKE.to_string()]),
            required: Some(true),
            ..an_enemy_unit()
        }],
        cry: Some(hook(move |ctx| match chosen_options(ctx).into_iter().next().as_deref() {
            Some(FREEZE) => freeze_enemies(ctx, vi),
            Some(TAKE) => take_and_pay(ctx),
            Some(DISCOVER) => discover_a_unit(),
            Some(COPIES) => draw_and_copy(vi),
            _ => vec![],
        })),
        resume: IndexMap::from([(PICKED, add_the_pick())]),
        ..Script::default()
    };
    let radiant = Script {
        targets: vec![an_enemy_unit()],
        cry: Some(hook(move |ctx| {
            let mut out = freeze_enemies(ctx, vi);
            out.extend(take_and_pay(ctx));
            out.extend(discover_a_unit());
            out.extend(draw_and_copy(vi));
            out
        })),
        resume: IndexMap::from([(PICKED, add_the_pick())]),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const VANILLA: &str = "core-008";
    const LOVE_BOMB: &str = "meditative-030-1";

    fn bob(seed: &str, radiant: bool, p1_library: Value, p2_field: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": p1_library },
            "p2": { "hand": [FILLER], "field": p2_field, "library": [FILLER, FILLER, FILLER] },
        }))
    }

    fn coins_of(s: &Scenario, player: PlayerId) -> usize {
        s.hand(player).iter().filter(|card| card.def_id == COIN).count()
    }

    fn first_option(s: &Scenario) -> String {
        let modes = s.prompt_modes();
        assert_eq!(s.state().pending.as_ref().map(|p| p.options.len()), Some(modes.len()), "every option is a Mode");
        modes[0].clone()
    }

    mod base {
        use super::*;

        #[test]
        fn r81_declares_four_modes_and_the_takes_target_alone() {
            let face = script().base;
            assert_eq!(face.modes[0].options, [FREEZE, TAKE, DISCOVER, COPIES]);
            assert_eq!(face.targets.len(), 1);
            assert_eq!(face.targets[0].for_modes.as_deref(), Some(&[TAKE.to_string()][..]));
        }

        #[test]
        fn r1174000_mode_1_freezes_every_enemy_unit() {
            let mut s = bob(
                "bob-freeze",
                false,
                json!([FILLER, FILLER]),
                json!([{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 2 }]),
            );
            s.play(ID, json!({ "zone": 1, "modes": [FREEZE] }));
            for lane in 1..=2 {
                assert!(s.unit(P2, lane).expect("an enemy Unit").frozen.is_some(), "lane {lane}");
            }
            assert!(s.unit(P1, 1).expect("Bob").frozen.is_none(), "Bob is not an enemy");
        }

        #[test]
        fn r1185003_mode_2_takes_the_declared_enemy_unit_into_your_hand_and_gives_3_coins() {
            let mut s = bob("bob-take", false, json!([FILLER, FILLER]), json!([{ "def": VANILLA, "lane": 3, "damage": 1 }]));
            let target = s.unit(P2, 3).expect("the enemy Unit");
            s.play(ID, json!({ "zone": 1, "modes": [TAKE], "targets": pick::instance(&target) }));
            let taken = s.card(&target).clone();
            assert_eq!(taken.zone, Zone::Hand { player: P1 });
            assert_eq!((taken.owner, taken.damage), (P1, 0));
            assert_eq!(coins_of(&s, P2), 3);
            assert_eq!(coins_of(&s, P1), 0);
        }

        #[test]
        fn r1185003_a_token_taken_ceases_to_exist_and_the_coins_are_still_given() {
            let mut s = bob("bob-token", false, json!([FILLER, FILLER]), json!([{ "def": "core-t-rush", "lane": 1 }]));
            let token = s.unit(P2, 1).expect("the Rush Token");
            s.play(ID, json!({ "zone": 1, "modes": [TAKE], "targets": pick::instance(&token) }));
            s.expect_in_zone(&token, "gone");
            assert_eq!(coins_of(&s, P2), 3);
        }

        #[test]
        fn r703_with_no_enemy_unit_the_take_is_not_offered_and_the_rest_are() {
            let s = bob("bob-no-target", false, json!([FILLER, FILLER]), json!([]));
            let me = s.hand(P1).into_iter().find(|card| card.def_id == ID).expect("Bob");
            let offered: Vec<Vec<String>> = s
                .plays_of(&me)
                .into_iter()
                .filter_map(|action| match action {
                    ActionBody::Play { modes, .. } => modes,
                    _ => None,
                })
                .collect();
            for mode in [FREEZE, DISCOVER, COPIES] {
                assert!(offered.iter().any(|modes| modes.first().map(String::as_str) == Some(mode)), "{mode}");
            }
            assert!(offered.iter().all(|modes| modes.first().map(String::as_str) != Some(TAKE)));
        }

        #[test]
        fn coins_reads_through_param() {
            let mut s = bob("bob-param", false, json!([FILLER, FILLER]), json!([{ "def": VANILLA, "lane": 1 }]));
            assert_eq!(crate::upgrade_number(&mut s, ID, "coins"), 2);
            let target = s.unit(P2, 1).expect("the enemy Unit");
            s.play(ID, json!({ "zone": 1, "modes": [TAKE], "targets": pick::instance(&target) }));
            assert_eq!(coins_of(&s, P2), 2);
        }

        #[test]
        fn mode_3_discovers_among_3_different_units_and_the_pick_is_radiant() {
            let mut s = bob("bob-discover", false, json!([FILLER, FILLER]), json!([]));
            s.play(ID, json!({ "zone": 1, "modes": [DISCOVER] }));
            let ids = s.prompt_modes();
            assert_eq!(ids.len(), 3);
            assert_eq!(s.state().pending.as_ref().map(|p| p.options.len()), Some(3), "every option is a Mode");
            for id in &ids {
                let def = def_of(Some(s.state()), id);
                assert_eq!(def.type_, CardType::Unit, "{id}");
                assert!(!def.token && id != ID, "{id}");
                assert!(set_ships(def.set), "{id}: a set that ships (R380)");
            }
            assert!(ids[0] != ids[1] && ids[1] != ids[2] && ids[0] != ids[2]);
            let pick = first_option(&s);
            s.answer(json!(pick.clone()));
            let added = s.hand(P1).into_iter().find(|card| card.def_id == pick).expect("the pick");
            assert!(added.radiant, "Make it Radiant");
        }

        #[test]
        fn r1185004_mode_4_draws_1_and_fills_your_hand_with_copies_of_it() {
            let mut s = bob("bob-copies", false, json!([VANILLA, FILLER, FILLER]), json!([]));
            s.play(ID, json!({ "zone": 1, "modes": [COPIES] }));
            let hand = s.hand(P1);
            assert_eq!(hand.len() as i32, hand_cap_of(s.state(), P1));
            assert_eq!(hand.iter().filter(|card| card.def_id == VANILLA).count(), hand.len() - 1);
        }

        fn frozen_board(seed: &str) -> Scenario {
            let mut s = bob(seed, false, json!([FILLER, FILLER, FILLER, FILLER]), json!([{ "def": VANILLA, "lane": 1 }]));
            s.play(ID, json!({ "zone": 1, "modes": [FREEZE] }));
            s
        }

        fn enemy_frozen(s: &Scenario) -> bool {
            s.unit(P2, 1).expect("the enemy Unit").frozen.is_some()
        }

        #[test]
        fn r8341003_the_freeze_lasts_two_of_the_enemys_turns() {
            let mut s = frozen_board("bob-freeze-two");
            s.end_turn().end_turn();
            assert!(enemy_frozen(&s), "still Frozen after the first of its controller's turns");
            s.end_turn().end_turn();
            assert!(!enemy_frozen(&s), "thawed at the second one's cleanup");
        }

        /// C #40 MC Tech: steals one of five enemy permanents at random.
        const MC_TECH: &str = "classic-040";

        #[test]
        fn r9243000_a_unit_bob_froze_then_stolen_stays_frozen_two_of_your_turns() {
            let field: Vec<Value> = (1..=5).map(|lane| json!({ "def": VANILLA, "lane": lane })).collect();
            let mut s = scenario(json!({
                "seed": "bob-freeze-stolen",
                "p1": { "hand": [ID, MC_TECH, FILLER], "library": [FILLER, FILLER, FILLER, FILLER], "mana": 10 },
                "p2": { "hand": [FILLER], "field": field, "library": [FILLER, FILLER, FILLER, FILLER] },
            }));
            s.play(ID, json!({ "zone": 1, "modes": [FREEZE] }));
            s.play(MC_TECH, json!({ "zone": 2 }));
            let stolen = (1..=5)
                .filter_map(|lane| s.unit(P1, lane))
                .find(|unit| unit.def_id == VANILLA)
                .expect("MC Tech stole a Unit");
            s.end_turn();
            assert!(s.card(&stolen).frozen.is_some(), "still Frozen after the first of your turns");
            s.end_turn().end_turn();
            assert!(s.card(&stolen).frozen.is_none(), "thawed at the second one's cleanup");
        }

        #[test]
        fn r767000_kept_before_balance_vi_the_freeze_lasts_one_turn() {
            crate::under_kept(ID, script_before_balance_vi(), || {
                let mut s = frozen_board("bob-freeze-kept");
                s.end_turn().end_turn();
                assert!(!enemy_frozen(&s));
            });
        }

        /// Core #1 Big D-fender: a Buff has a row to take on it, where none lands on a Vanilla (B3.4).
        const DEFENDER: &str = "core-001";

        fn copied(s: &Scenario) -> Vec<CardInstance> {
            s.hand(P1).into_iter().filter(|card| card.def_id == DEFENDER).collect()
        }

        #[test]
        fn r8341004_the_drawn_card_is_buffed_once_and_its_copies_carry_it() {
            let mut s = bob("bob-buffed-copies", false, json!([DEFENDER, FILLER, FILLER]), json!([]));
            s.play(ID, json!({ "zone": 1, "modes": [COPIES] }));
            let buffs = s
                .last_events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Upgraded { .. }))
                .count();
            assert_eq!(buffs, DRAWN_BUFFS as usize, "one Buff, on the drawn card alone");
            let cards = copied(&s);
            assert!(cards.len() > 1);
            assert!(cards[0].tuning.is_some() || cards[0].cost_mod != 0, "the drawn card is Buffed");
            for card in &cards {
                assert_eq!(card.tuning, cards[0].tuning, "each copy carries it");
                assert_eq!(card.cost_mod, cards[0].cost_mod, "a Cost row too");
            }
        }

        /// R8341004: every copy costs what the drawn card does, a Buff's Cost row included (R1242).
        #[test]
        fn r8341004_a_buff_that_lowers_the_cost_lowers_each_copys_too() {
            let mut cheaper = 0;
            for n in 0..24 {
                let mut s = bob(&format!("bob-buffed-cost-{n}"), false, json!([DEFENDER, FILLER, FILLER]), json!([]));
                s.play(ID, json!({ "zone": 1, "modes": [COPIES] }));
                let cards = copied(&s);
                if cards[0].cost_mod < 0 {
                    cheaper += 1;
                }
                assert!(cards.iter().all(|card| card.cost_mod == cards[0].cost_mod), "seed {n}");
            }
            assert!(cheaper > 0, "some seed's Buff took the Cost row");
        }

        #[test]
        fn r767000_kept_before_balance_vi_the_copies_are_unbuffed() {
            crate::under_kept(ID, script_before_balance_vi(), || {
                let mut s = bob("bob-copies-kept", false, json!([DEFENDER, FILLER, FILLER]), json!([]));
                s.play(ID, json!({ "zone": 1, "modes": [COPIES] }));
                let cards = copied(&s);
                assert!(cards.len() > 1);
                assert!(cards.iter().all(|card| card.tuning.is_none()));
            });
        }

        #[test]
        fn r596_mode_4_copies_nothing_when_the_draw_is_cast_on_draw() {
            let mut s = bob("bob-cast", false, json!([LOVE_BOMB]), json!([]));
            s.play(ID, json!({ "zone": 1, "modes": [COPIES] }));
            assert!(s.hand(P1).iter().all(|card| card.def_id != LOVE_BOMB));
            assert!(s.hand(P1).len() <= 2, "no copies: {:?}", s.hand(P1));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1185004_does_all_four_in_order() {
            let mut s = bob(
                "bob-radiant",
                true,
                json!([VANILLA, FILLER, FILLER]),
                json!([{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 2 }]),
            );
            let target = s.unit(P2, 1).expect("the enemy Unit to take");
            let kept = s.unit(P2, 2).expect("the enemy Unit left");
            s.play(ID, json!({ "zone": 1, "targets": pick::instance(&target) }));
            assert!(s.card(&kept).frozen.is_some());
            assert_eq!(s.card(&target).zone, Zone::Hand { player: P1 });
            assert_eq!(coins_of(&s, P2), 3);
            let pick = first_option(&s);
            let before = s.hand(P1).len();
            s.answer(json!(pick.clone()));
            let hand = s.hand(P1);
            assert!(hand.iter().any(|card| card.def_id == pick && card.radiant));
            assert_eq!(hand.len() as i32, hand_cap_of(s.state(), P1));
            let drawn = hand
                .iter()
                .filter(|card| card.def_id == VANILLA && card.id != target.id && !card.radiant)
                .count();
            assert_eq!(drawn, hand.len() - before - 1, "the draw and its copies fill the rest");
            assert_no_prompt(&s);
        }

        #[test]
        fn r1185004_with_no_enemy_unit_the_take_does_nothing_and_no_coins_are_given() {
            // Its Units join the Discover's pool, so "bob-radiant-empty" offers C #66 EU Striker first, which
            // summons itself from the hand once Bob resolves (R401, R548); the seed is the first whose
            // Radiant pick is still in the hand.
            let seed = seed_where("bob-radiant-empty", |seed| {
                let mut s = bob(seed, true, json!([VANILLA, FILLER]), json!([]));
                s.play(ID, json!({ "zone": 1 }));
                let pick = first_option(&s);
                s.answer(json!(pick.clone()));
                s.hand(P1).iter().any(|card| card.def_id == pick && card.radiant)
            });
            let mut s = bob(&seed, true, json!([VANILLA, FILLER]), json!([]));
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(coins_of(&s, P2), 0);
            let pick = first_option(&s);
            s.answer(json!(pick));
            assert_eq!(s.hand(P1).len() as i32, hand_cap_of(s.state(), P1));
        }
    }
}
