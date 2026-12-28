//! The Zephyrs scorer (SPEC §10.7's scorer bullet, R29, §8 #97; BUILD M3-T7).
//!
//! Each ranking pins a pool and state, never the weights (§10.7: "the weights are engine constants, tested
//! against fixed states"): retuning SCORER_WEIGHTS without reordering the priorities leaves it green.
//! The pool is every shipped set (R1446), read off `SHIPPED_SETS`.

use std::cmp::Ordering;

use jackioh_engine::config::SCORER_SEARCH_SAMPLE;
use jackioh_engine::state::{ModifierExpiry, ModifierKind, PlayerModifier};
use jackioh_engine::subsystems::scorer::{
    ScorePriority, Scored, ScorerOptions, ZEPHYRS_INDEX, candidate_defs, compare_scored, dry_runs_in,
    projected_board_damage, rank, top_three,
};
use jackioh_engine::testkit::*;

use super::fixtures::harness::{new_game, put_at as put, slot};

const P1: PlayerId = PlayerId::P1;
const P2: PlayerId = PlayerId::P2;

fn def(name: &str, args: Value) -> CardDef {
    let index = args["index"].clone();
    let cost = args.get("cost").cloned().unwrap_or(json!(1));
    let type_ = args.get("type").cloned().unwrap_or(json!("Unit"));
    let attack = args.get("attack").cloned();
    let health = args.get("health").cloned();
    let keywords = args.get("keywords").cloned().unwrap_or(json!([]));
    let mut base = serde_json::Map::new();
    if type_ == json!("Unit") {
        if let Some(attack) = &attack {
            base.insert("attack".to_string(), attack.clone());
        }
        if let Some(health) = &health {
            base.insert("health".to_string(), health.clone());
        }
    }
    base.insert("keywords".to_string(), keywords.clone());
    base.insert("text".to_string(), json!(name));
    let base = Value::Object(base);
    let radiant = match args.get("radiant") {
        None => base.clone(),
        Some(radiant) => {
            let mut face = serde_json::Map::new();
            if let Some(attack) = radiant.get("attack").cloned().or(attack) {
                face.insert("attack".to_string(), attack);
            }
            if let Some(health) = radiant.get("health").cloned().or(health) {
                face.insert("health".to_string(), health);
            }
            face.insert(
                "keywords".to_string(),
                radiant.get("keywords").cloned().unwrap_or(keywords),
            );
            face.insert("text".to_string(), json!(format!("{name} radiant")));
            Value::Object(face)
        }
    };
    json_as(json!({
        "id": format!("sco-{name}"),
        "index": index,
        "name": format!("{name} (scorer)"),
        "set": args.get("set").cloned().unwrap_or(json!("Core")),
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": args.get("token").cloned().unwrap_or(json!(false)),
        "cost": cost,
        "base": base,
        "radiant": radiant,
    }))
}

/// Charge: can hit the hero the turn it lands (§6.1).
const CHARGER: &str = "sco-charger";
fn charger() -> CardDef {
    def(
        "charger",
        json!({ "index": "10", "cost": 1, "attack": 4, "health": 4, "keywords": [{ "kind": "Charge" }] }),
    )
}
/// Best stats per mana: every priority test's control.
const BIG_BODY: &str = "sco-big-body";
fn big_body() -> CardDef {
    def(
        "big-body",
        json!({ "index": "20", "cost": 2, "attack": 9, "health": 9 }),
    )
}
/// Poisonous destroys any unit it damages (§6.1).
const POISON_SNAKE: &str = "sco-poison";
fn poison_snake() -> CardDef {
    def(
        "poison",
        json!({ "index": "30", "cost": 1, "attack": 1, "health": 1, "keywords": [{ "kind": "Poisonous" }] }),
    )
}
/// Lifesteal: the one printed heal (§6.1, §4.4 step 8).
const HEALER: &str = "sco-healer";
fn healer() -> CardDef {
    def(
        "healer",
        json!({ "index": "40", "cost": 1, "attack": 3, "health": 3, "keywords": [{ "kind": "Lifesteal" }] }),
    )
}
const VANILLA: &str = "sco-vanilla";
fn vanilla() -> CardDef {
    def(
        "vanilla",
        json!({ "index": "50", "cost": 1, "attack": 2, "health": 2 }),
    )
}
/// A spell: no stats or machine-readable text, so no score.
const CHEAP_SPELL: &str = "sco-spell";
fn cheap_spell() -> CardDef {
    def("spell", json!({ "index": "60", "cost": 0, "type": "Spell" }))
}
/// A backrow permanent keeps working once landed (§3.2).
const TRAP_CARD: &str = "sco-trap";
fn trap_card() -> CardDef {
    def("trap", json!({ "index": "70", "cost": 1, "type": "Trap" }))
}
/// Reborn: two bodies from one card.
const REBORNER: &str = "sco-reborn";
fn reborner() -> CardDef {
    def(
        "reborn",
        json!({ "index": "80", "cost": 2, "attack": 2, "health": 2, "keywords": [{ "kind": "Reborn" }] }),
    )
}
/// Charge the viewer cannot afford here: never lethal.
const BIG_CHARGER: &str = "sco-big-charger";
fn big_charger() -> CardDef {
    def(
        "big-charger",
        json!({ "index": "90", "cost": 5, "attack": 9, "health": 9, "keywords": [{ "kind": "Charge" }] }),
    )
}
/// #97 radiant: radiant picks score a radiant-only body on that face (§5.2).
const SLEEPER: &str = "sco-sleeper";
fn sleeper() -> CardDef {
    def(
        "sleeper",
        json!({ "index": "85", "cost": 1, "attack": 0, "health": 1, "radiant": { "attack": 20, "health": 20 } }),
    )
}

/// R29: the scorer never offers Zephyrs itself.
const ZEPHYRS: &str = "sco-zephyrs";
fn zephyrs() -> CardDef {
    def(
        "zephyrs",
        json!({ "index": ZEPHYRS_INDEX, "cost": 0, "type": "Spell" }),
    )
}
/// §5.1: `query` never returns a token.
const TOKEN: &str = "sco-token";
fn token() -> CardDef {
    def(
        "token",
        json!({ "index": "T-scorer", "cost": 1, "attack": 9, "health": 9, "token": true }),
    )
}
/// R1420, R1446: an unshipped set's card, better than all above.
const UNSHIPPED: &str = "sco-unshipped";
fn unshipped() -> CardDef {
    def(
        "unshipped",
        json!({ "index": "1", "cost": 1, "attack": 9, "health": 9, "set": SetName::Boss.as_str() }),
    )
}

/// A 12-health enemy body only Poisonous answers, from printed data (§6.1).
const WALL: &str = "sco-wall";
fn wall() -> CardDef {
    def(
        "wall",
        json!({ "index": "95", "cost": 1, "attack": 2, "health": 12 }),
    )
}

fn pool() -> Vec<CardDef> {
    vec![
        charger(),
        big_body(),
        poison_snake(),
        healer(),
        vanilla(),
        cheap_spell(),
        trap_card(),
        reborner(),
        big_charger(),
        sleeper(),
    ]
}

fn defs() -> Vec<CardDef> {
    let mut defs = pool();
    defs.extend([zephyrs(), token(), unshipped()]);
    defs
}

fn game(seed: &str, extra: &[CardDef]) -> GameState {
    let mut state = new_game(seed, None);
    let mut catalog = CardDefs::new();
    for entry in defs().into_iter().chain(extra.iter().cloned()) {
        catalog.insert(entry.id.clone(), entry);
    }
    register_catalog(catalog);
    state.turn = 3;
    state.active = P1;
    state
}

/// R1446: a 1/1 for 1 per shipped set, all at index 7. Ids run against catalog order (the last set's is
/// lowest), so only the id orders them.
fn one_of_each_shipped_set() -> Vec<CardDef> {
    SHIPPED_SETS
        .iter()
        .enumerate()
        .map(|(n, set)| {
            def(
                &format!("shipped-{}", SHIPPED_SETS.len() - 1 - n),
                json!({ "index": "7", "set": set.as_str(), "attack": 1, "health": 1 }),
            )
        })
        .collect()
}

fn scored_ids(scored: &[Scored]) -> Vec<String> {
    scored.iter().map(|entry| entry.def.id.clone()).collect()
}

fn no_options() -> ScorerOptions {
    ScorerOptions::default()
}

fn radiant_picks() -> ScorerOptions {
    ScorerOptions { radiant: Some(true) }
}

fn index_of(list: &[String], id: &str) -> usize {
    list.iter()
        .position(|entry| entry == id)
        .unwrap_or_else(|| panic!("{id} is not ranked"))
}

mod the_zephyrs_scorer_r29_m3_t7 {
    use super::*;

    #[test]
    fn r29_r1446_ranks_every_non_token_card_of_a_shipped_set_except_97_itself() {
        let state = game("scorer-pool", &[]);

        let mut candidates: Vec<String> = candidate_defs().iter().map(|entry| entry.id.clone()).collect();
        candidates.sort();
        let mut expected: Vec<String> = pool().iter().map(|entry| entry.id.clone()).collect();
        expected.sort();
        assert_eq!(candidates, expected);
        let ranked = rank(&state, P1, &no_options());
        assert_eq!(ranked.len(), pool().len());
        assert!(!scored_ids(&ranked).contains(&ZEPHYRS.to_string()));
        assert!(!scored_ids(&ranked).contains(&TOKEN.to_string()));
        assert!(!scored_ids(&ranked).contains(&UNSHIPPED.to_string()));
    }

    #[test]
    fn r29_is_deterministic_the_same_state_always_produces_the_same_order() {
        let mut state = game("scorer-determinism", &[]);
        put(&mut state, BIG_BODY, slot(P2, Row::Units, 3));
        state.players.p1.hero.health = 7;
        state.players.p1.mana.current = 3;

        let first = scored_ids(&rank(&state, P1, &no_options()));
        assert_eq!(scored_ids(&rank(&state, P1, &no_options())), first);
        assert_eq!(scored_ids(&rank(&state, P1, &no_options())), first);
        // §9.3: a JSON round-tripped copy ranks the same.
        assert_eq!(scored_ids(&rank(&state.clone(), P1, &no_options())), first);
        // A total order belongs to the pool, not the asking seat.
        assert_eq!(scored_ids(&rank(&state, P2, &no_options())).len(), pool().len());
    }

    #[test]
    fn r29_returns_a_total_order_no_two_candidates_tie_whatever_the_weights_are() {
        let state = game("scorer-total-order", &[]);
        let ranked = rank(&state, P1, &no_options());

        let unique: IndexSet<String> = scored_ids(&ranked).into_iter().collect();
        assert_eq!(unique.len(), ranked.len());
        for i in 1..ranked.len() {
            let before = &ranked[i - 1];
            let after = &ranked[i];
            assert!(before.score >= after.score);
            assert_eq!(compare_scored(before, after), Ordering::Less);
            assert_eq!(compare_scored(after, before), Ordering::Greater);
        }

        // The comparator orders them, not the catalog.
        let mut shuffled: Vec<Scored> = ranked.clone();
        shuffled.reverse();
        shuffled.sort_by(compare_scored);
        assert_eq!(scored_ids(&shuffled), scored_ids(&ranked));
    }

    #[test]
    fn r29_ranks_a_card_that_enables_lethal_first_and_only_while_the_viewer_can_pay_for_it() {
        let mut state = game("scorer-lethal", &[]);
        // 2 damage on board, enemy hero at 6: the 4-attack Charge body closes it.
        put(&mut state, VANILLA, slot(P1, Row::Units, 1));
        state.players.p2.hero.health = 6;
        state.players.p1.mana.current = 4;

        assert_eq!(projected_board_damage(&state, P1), 2);

        let ranked = rank(&state, P1, &no_options());
        assert_eq!(ranked[0].def.id, CHARGER);
        assert_eq!(ranked[0].priority, ScorePriority::Lethal);
        // The 5-cost Charge body would be lethal too, but 4 mana cannot pay.
        let lethal: Vec<String> = ranked
            .iter()
            .filter(|entry| entry.priority == ScorePriority::Lethal)
            .map(|entry| entry.def.id.clone())
            .collect();
        assert_eq!(lethal, vec![CHARGER.to_string()]);
        assert_eq!(top_three(&state, P1, &no_options())[0].def.id, CHARGER);

        // With no mana nothing is lethal: back to stats per mana.
        state.players.p1.mana.current = 0;
        let broke = rank(&state, P1, &no_options());
        assert!(broke.iter().all(|entry| entry.priority != ScorePriority::Lethal));
        assert_eq!(broke[0].def.id, BIG_BODY);

        // Enemy Armor takes the swing out of lethal range (§4.4 step 2, R44).
        state.players.p1.mana.current = 4;
        state.players.p2.hero.armor = 2;
        assert_eq!(projected_board_damage(&state, P1), 0);
        assert!(
            rank(&state, P1, &no_options())
                .iter()
                .all(|entry| entry.priority != ScorePriority::Lethal)
        );
    }

    /// R9665000: `extra` spells past the sample's size, each finishing the enemy hero, on the state a real game
    /// and a search's world rank.
    fn burns(extra: usize) -> Vec<CardDef> {
        (0..extra)
            .map(|n| {
                let args = json!({ "index": (1000 + n).to_string(), "type": "Spell" });
                def(&format!("burn-{n:04}"), args)
            })
            .collect()
    }

    fn finishes(_def_id: &str) -> CardScripts {
        let deal = || Script {
            cry: Some(hook(|_| {
                vec![effects::damage(json_as(
                    json!({ "to": { "of": "enemyHero" }, "amount": 3 }),
                ))]
            })),
            ..Script::default()
        };
        CardScripts {
            base: deal(),
            radiant: deal(),
        }
    }

    fn lethals(ranked: &[Scored]) -> usize {
        ranked
            .iter()
            .filter(|entry| entry.priority == ScorePriority::Lethal && entry.def.type_ == CardType::Spell)
            .count()
    }

    #[test]
    fn r9665000_a_search_s_world_dry_runs_an_even_sample_of_the_pool_and_a_game_all_of_it() {
        let extra = burns(SCORER_SEARCH_SAMPLE * 3);
        let mut state = game("scorer-sample", &extra);
        register_scripts(
            extra
                .iter()
                .map(|def| (def.id.clone(), finishes(&def.id)))
                .collect(),
        );
        state.phase = Phase::Main;
        state.players.p1.mana.current = 1;
        state.players.p2.hero.health = 3;

        let real = rank(&state, P1, &no_options());
        assert_eq!(
            lethals(&real),
            extra.len(),
            "PREMISE: every Burn finishes the enemy hero"
        );

        state.searched.0 = true;
        let searched = rank(&state, P1, &no_options());
        let tried = lethals(&searched);
        assert!(
            (SCORER_SEARCH_SAMPLE / 2..=SCORER_SEARCH_SAMPLE).contains(&tried),
            "{tried} of {} dry-run",
            extra.len()
        );
        assert_eq!(searched.len(), real.len(), "the rest still rank, by printed data");
        assert_eq!(
            top_three(&state, P1, &no_options())[0].priority,
            ScorePriority::Lethal
        );
    }

    #[test]
    fn r9665000_a_pool_no_larger_than_the_sample_is_dry_run_whole() {
        let mut state = game("scorer-sample-small", &[]);
        state.searched.0 = true;
        assert!((0..SCORER_SEARCH_SAMPLE).all(|at| dry_runs_in(&state, SCORER_SEARCH_SAMPLE, at)));
        assert!(!dry_runs_in(&state, SCORER_SEARCH_SAMPLE + 1, 1));
        state.searched.0 = false;
        assert!(dry_runs_in(&state, SCORER_SEARCH_SAMPLE + 1, 1));
    }

    #[test]
    fn r9665000_only_a_search_s_step_marks_its_world() {
        jackioh_cards::register_all();
        let library = json!({ "library": ["core-019", "core-019", "core-019"] });
        let state = scenario(json!({ "p1": library, "p2": library })).state().clone();
        let end = Action::new(ActionBody::EndTurn, P1, "end");
        let searched = reduce_unpiloted(&state, &end);
        assert!(searched.error.is_none() && searched.state.searched.0);
        let back = reduce(&searched.state, &Action::new(ActionBody::EndTurn, P2, "back"));
        assert!(back.error.is_none(), "{:?}", back.error);
        assert!(!back.state.searched.0);
        assert!(!reduce(&state, &end).state.searched.0);
    }

    #[test]
    fn r29_ranks_clearing_the_enemy_board_above_stats_per_mana() {
        let mut state = game("scorer-clear", &[wall()]);
        put(&mut state, WALL, slot(P2, Row::Units, 2));

        let ranked = rank(&state, P1, &no_options());
        assert_eq!(ranked[0].def.id, POISON_SNAKE);
        assert_eq!(ranked[0].priority, ScorePriority::Clear);
        // The biggest body cannot answer a 12-health unit: the fallback.
        let big = ranked
            .iter()
            .find(|entry| entry.def.id == BIG_BODY)
            .expect("the big body is ranked");
        assert_eq!(big.priority, ScorePriority::Value);
        let order = scored_ids(&ranked);
        assert!(index_of(&order, POISON_SNAKE) < index_of(&order, BIG_BODY));
    }

    #[test]
    fn r29_gives_partial_credit_when_a_card_answers_only_part_of_the_enemy_board() {
        let mut state = game("scorer-partial-clear", &[wall()]);
        put(&mut state, WALL, slot(P2, Row::Units, 2));
        put(&mut state, WALL, slot(P2, Row::Units, 3));

        let ranked = rank(&state, P1, &no_options());
        let poison = ranked
            .iter()
            .find(|entry| entry.def.id == POISON_SNAKE)
            .expect("the snake is ranked");
        let plain = ranked
            .iter()
            .find(|entry| entry.def.id == VANILLA)
            .expect("the vanilla body is ranked");

        // One kill of two is no clear but beats answering nothing.
        assert_eq!(poison.priority, ScorePriority::Value);
        assert!(poison.parts.kills > 0.0);
        assert_eq!(poison.parts.clear, 0.0);
        assert_eq!(plain.parts.kills, 0.0);
        let order = scored_ids(&ranked);
        assert!(index_of(&order, POISON_SNAKE) < index_of(&order, VANILLA));
    }

    #[test]
    fn r29_ranks_a_heal_first_only_while_the_viewers_hero_is_below_10() {
        let mut state = game("scorer-heal", &[]);
        state.players.p1.hero.health = SCORER_LOW_HEALTH - 1;

        let low = rank(&state, P1, &no_options());
        assert_eq!(low[0].def.id, HEALER);
        assert_eq!(low[0].priority, ScorePriority::Heal);

        // At exactly 10 the hero is not below 10: the heal is worth its body only.
        state.players.p1.hero.health = SCORER_LOW_HEALTH;
        let fine = rank(&state, P1, &no_options());
        assert!(fine.iter().all(|entry| entry.priority != ScorePriority::Heal));
        assert_eq!(fine[0].def.id, BIG_BODY);
    }

    #[test]
    fn r29_falls_back_to_stats_per_mana_plus_draw_value_and_the_discover_offers_the_top_3() {
        let state = game("scorer-top-three", &[]);
        let ranked = rank(&state, P1, &no_options());

        // Nothing lethal, no enemy board, hero at full.
        assert!(ranked.iter().all(|entry| entry.priority == ScorePriority::Value));
        assert_eq!(
            scored_ids(&ranked),
            vec![
                BIG_BODY,     // 18 stats for 2 mana
                CHARGER,      // 8 stats for 1 mana
                HEALER,       // 6 stats for 1 mana
                REBORNER,     // 4 stats for 2 mana, plus a second body
                VANILLA,      // 4 stats for 1 mana
                BIG_CHARGER,  // 18 stats for 5 mana
                POISON_SNAKE, // 2 stats for 1 mana
                TRAP_CARD,    // no stats, but it stays on the board
                SLEEPER,      // 1 stat for 1 mana on its base face
                CHEAP_SPELL,  // no stats, and its text is not machine-readable
            ]
        );

        let three = top_three(&state, P1, &no_options());
        assert_eq!(three.len(), 3);
        assert_eq!(scored_ids(&three), vec![BIG_BODY, CHARGER, HEALER]);
        assert_eq!(scored_ids(&three), scored_ids(&ranked[..3]));
    }

    #[test]
    fn spec_8_97_radiant_scores_the_radiant_face_of_each_candidate() {
        let state = game("scorer-radiant", &[]);

        assert_eq!(rank(&state, P1, &no_options())[0].def.id, BIG_BODY);
        // The sleeper, a 0/1 with a 20/20 radiant face, leads radiant picks (§5.2).
        assert_eq!(rank(&state, P1, &radiant_picks())[0].def.id, SLEEPER);
        assert_eq!(
            scored_ids(&top_three(&state, P1, &radiant_picks())),
            vec![SLEEPER, BIG_BODY, CHARGER]
        );
    }
}

mod r1446_the_perfect_pool {
    use super::*;

    #[test]
    fn r1446_the_pool_is_every_non_token_card_of_every_set_that_ships_but_97() {
        let extra = one_of_each_shipped_set();
        let state = game("scorer-shipped-pool", &extra);

        let mut candidates: Vec<String> = candidate_defs().iter().map(|entry| entry.id.clone()).collect();
        candidates.sort();
        let mut expected: Vec<String> = defs()
            .into_iter()
            .chain(extra.iter().cloned())
            .filter(|entry| !entry.token && SHIPPED_SETS.contains(&entry.set) && entry.id != ZEPHYRS)
            .map(|entry| entry.id)
            .collect();
        expected.sort();
        assert_eq!(candidates, expected);
        for set in SHIPPED_SETS {
            assert!(
                candidate_defs().iter().any(|entry| entry.set == set),
                "{set} is in the pool"
            );
        }
        assert!(!candidates.contains(&UNSHIPPED.to_string()));
        assert_eq!(rank(&state, P1, &no_options()).len(), expected.len());
    }

    #[test]
    fn r1446_a_set_that_has_not_shipped_joins_the_pool_under_preview_and_only_then() {
        let state = game("scorer-preview", &[]);
        let in_pool = || candidate_defs().iter().any(|entry| entry.id == UNSHIPPED);

        assert!(!in_pool());
        {
            let _preview = preview_sets(&[SetName::Boss]);
            assert!(in_pool());
            // A 9/9 for 1, the pool's best stats per mana, ranks first.
            assert_eq!(rank(&state, P1, &no_options())[0].def.id, UNSHIPPED);
        }
        assert!(!in_pool());
        assert!(!scored_ids(&rank(&state, P1, &no_options())).contains(&UNSHIPPED.to_string()));
    }

    #[test]
    fn r1446_a_card_from_outside_core_ranks_first_when_only_it_enables_lethal() {
        // A Classic 5/1 Charge for 1. p2 at 5, no boards: the Core 4/4 Charge is 1 short, the 5-cost one past
        // 4 mana, so only this is lethal.
        const CLASSIC_CHARGER: &str = "sco-classic-charger";
        let classic_charger = def(
            "classic-charger",
            json!({ "index": "10", "set": "Classic", "cost": 1, "attack": 5, "health": 1, "keywords": [{ "kind": "Charge" }] }),
        );
        let mut state = game("scorer-classic-lethal", &[classic_charger]);
        state.players.p2.hero.health = 5;
        state.players.p1.mana.current = 4;

        let ranked = rank(&state, P1, &no_options());
        assert_eq!(ranked[0].def.id, CLASSIC_CHARGER);
        assert_eq!(ranked[0].def.set, SetName::Classic);
        assert_eq!(ranked[0].priority, ScorePriority::Lethal);
        let lethal: Vec<String> = ranked
            .iter()
            .filter(|entry| entry.priority == ScorePriority::Lethal)
            .map(|entry| entry.def.id.clone())
            .collect();
        assert_eq!(lethal, vec![CLASSIC_CHARGER.to_string()]);
        assert_eq!(top_three(&state, P1, &no_options())[0].def.id, CLASSIC_CHARGER);
    }

    #[test]
    fn r1446_radiant_picks_score_the_radiant_face_of_a_card_of_any_shipped_set() {
        // A Classic+ 0/1 with a 40/40 Radiant face: low on base, first on radiant picks, past the Core 20/20.
        const PLUS_SLEEPER: &str = "sco-plus-sleeper";
        let plus_sleeper = def(
            "plus-sleeper",
            json!({ "index": "86", "set": "Classic+", "cost": 1, "attack": 0, "health": 1, "radiant": { "attack": 40, "health": 40 } }),
        );
        let state = game("scorer-plus-radiant", &[plus_sleeper]);

        let base = scored_ids(&rank(&state, P1, &no_options()));
        assert_eq!(base[0], BIG_BODY);
        assert!(index_of(&base, PLUS_SLEEPER) > 2);
        let radiant = rank(&state, P1, &radiant_picks());
        assert_eq!(radiant[0].def.id, PLUS_SLEEPER);
        assert_eq!(radiant[0].def.set, SetName::ClassicPlus);
        assert_eq!(
            scored_ids(&top_three(&state, P1, &radiant_picks())),
            vec![PLUS_SLEEPER, SLEEPER, BIG_BODY]
        );
    }

    #[test]
    fn r1446_an_index_repeated_across_sets_is_settled_by_the_id() {
        let extra = one_of_each_shipped_set();
        let state = game("scorer-repeated-index", &extra);
        let ranked = rank(&state, P1, &no_options());

        let shipped: Vec<&Scored> = ranked
            .iter()
            .filter(|entry| entry.def.id.starts_with("sco-shipped-"))
            .collect();
        assert_eq!(shipped.len(), SHIPPED_SETS.len());
        // One score and index for all, so §5's index cannot order them.
        assert!(
            shipped
                .iter()
                .all(|entry| entry.score == shipped[0].score && entry.def.index == "7")
        );
        let order: Vec<String> = shipped.iter().map(|entry| entry.def.id.clone()).collect();
        let mut by_id = order.clone();
        by_id.sort();
        assert_eq!(order, by_id);
        // …and the catalog handed them over the other way: not the query's order.
        let handed: Vec<String> = candidate_defs()
            .iter()
            .filter(|entry| entry.id.starts_with("sco-shipped-"))
            .map(|entry| entry.id.clone())
            .collect();
        assert_ne!(handed, by_id);
    }
}

/// R5183000 (issue #5242): the board's hits on the enemy hero, and a Charge candidate's, are one series
/// against the hero's own Armor, smallest first, each hit it meets wearing 1 off it. A grant's or
/// modifier's Armor stays whole; a Pierce hit neither meets nor wears it.
mod r5183000_the_armor_wears_hit_by_hit {
    use super::*;

    const ONE_ATTACK: &str = "sco-one";
    fn one_attack() -> CardDef {
        def("one", json!({ "index": "11", "attack": 1, "health": 1 }))
    }
    const FIVE_ATTACK: &str = "sco-five";
    fn five_attack() -> CardDef {
        def("five", json!({ "index": "12", "attack": 5, "health": 5 }))
    }
    const PIERCER: &str = "sco-piercer";
    fn piercer() -> CardDef {
        def(
            "piercer",
            json!({ "index": "13", "attack": 2, "health": 2, "keywords": [{ "kind": "Pierce" }] }),
        )
    }
    /// A Charge body that adds no hit of its own.
    const ZERO_CHARGER: &str = "sco-zero-charger";
    fn zero_charger() -> CardDef {
        def(
            "zero-charger",
            json!({ "index": "14", "attack": 0, "health": 1, "keywords": [{ "kind": "Charge" }] }),
        )
    }
    /// The issue's (4)-cost 4-attack Charge.
    const COSTLY_CHARGER: &str = "sco-costly-charger";
    fn costly_charger() -> CardDef {
        def(
            "costly-charger",
            json!({ "index": "15", "cost": 4, "attack": 4, "health": 4, "keywords": [{ "kind": "Charge" }] }),
        )
    }

    /// The §10.7 priority `id` ranks at for p1.
    fn priority_of(state: &GameState, id: &str) -> ScorePriority {
        rank(state, P1, &no_options())
            .into_iter()
            .find(|entry| entry.def.id == id)
            .unwrap_or_else(|| panic!("{id} is not ranked"))
            .priority
    }

    #[test]
    fn r5183000_three_2_attack_units_into_2_armor_of_the_heros_own_deal_3() {
        let mut state = game("r5183000-three-into-two", &[]);
        state.players.p2.hero.armor = 2;
        put(&mut state, VANILLA, slot(P1, Row::Units, 1));
        // One hit alone: the Armor takes it whole.
        assert_eq!(projected_board_damage(&state, P1), 0);

        put(&mut state, VANILLA, slot(P1, Row::Units, 2));
        put(&mut state, VANILLA, slot(P1, Row::Units, 3));
        // 0, then 2 − 1, then 2 past no Armor.
        assert_eq!(projected_board_damage(&state, P1), 3);
        assert_eq!(state.players.p2.hero.armor, 2, "a projection writes no state");
    }

    #[test]
    fn r5183000_hits_of_1_and_5_into_3_armor_deal_3_smallest_first() {
        let mut state = game("r5183000-smallest-first", &[one_attack(), five_attack()]);
        state.players.p2.hero.armor = 3;
        // In board order the 5 goes first (2, then 0); smallest first, the 1 wears Armor to 2, the 5 deals 3.
        put(&mut state, FIVE_ATTACK, slot(P1, Row::Units, 1));
        put(&mut state, ONE_ATTACK, slot(P1, Row::Units, 2));
        assert_eq!(projected_board_damage(&state, P1), 3);
    }

    #[test]
    fn r5183000_a_pierce_hit_neither_meets_nor_wears_the_armor() {
        let mut state = game("r5183000-pierce", &[piercer()]);
        state.players.p2.hero.armor = 2;
        put(&mut state, PIERCER, slot(P1, Row::Units, 1));
        put(&mut state, VANILLA, slot(P1, Row::Units, 2));
        put(&mut state, VANILLA, slot(P1, Row::Units, 3));
        // The Pierce hit lands whole, the Armor stays 2: 2 + 0 + (2 − 1).
        assert_eq!(projected_board_damage(&state, P1), 3);
    }

    #[test]
    fn r5183000_a_modifiers_armor_stays_whole_across_the_series() {
        let mut state = game("r5183000-modifier", &[]);
        state.players.p2.hero.armor = 1;
        state.players.p2.mods.push(PlayerModifier {
            id: "r5183000-armor".into(),
            expiry: ModifierExpiry::Never,
            kind: ModifierKind::HeroArmor { amount: 1 },
        });
        for lane in 1..=3 {
            put(&mut state, VANILLA, slot(P1, Row::Units, lane));
        }
        // Armor 2, one point of it the modifier's: 0, then 2 − 1 twice.
        assert_eq!(projected_board_damage(&state, P1), 2);
    }

    #[test]
    fn r5183000_a_charge_body_is_lethal_once_the_boards_hit_wears_the_armor() {
        for main in [false, true] {
            // No dry run: the printed Charge body is read; in the main phase the dry run plays it.
            let at = |health: i32| {
                let mut state = game("r5183000-charge", &[costly_charger()]);
                if main {
                    state.phase = Phase::Main;
                }
                put(&mut state, VANILLA, slot(P1, Row::Units, 1));
                state.players.p1.mana.current = 4;
                state.players.p2.hero.health = health;
                state.players.p2.hero.armor = 2;
                state
            };

            // The 2 wears the Armor to 1; the 4 deals 3.
            let state = at(3);
            for charger in [CHARGER, COSTLY_CHARGER] {
                assert_eq!(
                    priority_of(&state, charger),
                    ScorePriority::Lethal,
                    "{charger} at 3 health, main phase {main}"
                );
            }
            let state = at(4);
            for charger in [CHARGER, COSTLY_CHARGER] {
                assert_ne!(
                    priority_of(&state, charger),
                    ScorePriority::Lethal,
                    "{charger} at 4 health, main phase {main}"
                );
            }
        }
    }

    /// The dry run's lethal flag reads `projected_board_damage`, like the autopilot's `trial`.
    #[test]
    fn r5183000_the_dry_run_reads_the_boards_hits_wearing_the_armor() {
        let mut state = game("r5183000-dry-run", &[zero_charger()]);
        state.phase = Phase::Main;
        for lane in 1..=3 {
            put(&mut state, VANILLA, slot(P1, Row::Units, lane));
        }
        state.players.p1.mana.current = 4;
        state.players.p2.hero.health = 3;
        state.players.p2.hero.armor = 2;
        assert_eq!(priority_of(&state, ZERO_CHARGER), ScorePriority::Lethal);

        // Without a dry run the printed body counts only if it adds to the board's damage.
        state.phase = Phase::Setup;
        assert_ne!(priority_of(&state, ZERO_CHARGER), ScorePriority::Lethal);
    }
}

/// Issue #7230: §4.2 step 3, a Charge body is walled only by a Taunt it could attack, in both paths (`main`).
mod a_charge_body_is_walled_only_by_a_taunt_it_could_attack {
    use jackioh_engine::script::{AuraEntry, CardScripts, Script, StatMod, StaticFlags, aura_hook};
    use jackioh_engine::state::{CardInstance, find_instance_mut, new_instance};

    use super::*;

    const TAUNT: &str = "sco-taunt";
    fn taunt() -> CardDef {
        def(
            "taunt",
            json!({ "index": "16", "attack": 1, "health": 5, "keywords": [{ "kind": "Taunt" }] }),
        )
    }
    const FLYING_TAUNT: &str = "sco-flying-taunt";
    fn flying_taunt() -> CardDef {
        def(
            "flying-taunt",
            json!({
                "index": "17", "attack": 1, "health": 5,
                "keywords": [{ "kind": "Taunt" }, { "kind": "Flying" }],
            }),
        )
    }
    const FLYING_CHARGER: &str = "sco-flying-charger";
    fn flying_charger() -> CardDef {
        def(
            "flying-charger",
            json!({
                "index": "18", "attack": 4, "health": 4,
                "keywords": [{ "kind": "Charge" }, { "kind": "Flying" }],
            }),
        )
    }
    const RANGED_CHARGER: &str = "sco-ranged-charger";
    fn ranged_charger() -> CardDef {
        def(
            "ranged-charger",
            json!({
                "index": "19", "attack": 4, "health": 4,
                "keywords": [{ "kind": "Charge" }, { "kind": "Ranged" }],
            }),
        )
    }
    /// R446: a backrow carrier (Classic+ #33's shape).
    const CARRIER: &str = "sco-carrier";
    fn carrier() -> CardDef {
        def(
            "carrier",
            json!({ "index": "21", "cost": 2, "type": "Field Spell" }),
        )
    }
    /// R1194000: an aura giving its controller's Units, in hand and on the field, Flying (Classic+ #33's).
    const WINGS: &str = "sco-wings";
    fn wings() -> CardDef {
        def(
            "wings",
            json!({ "index": "22", "cost": 2, "type": "Field Spell" }),
        )
    }

    fn extra() -> Vec<CardDef> {
        vec![
            taunt(),
            flying_taunt(),
            flying_charger(),
            ranged_charger(),
            carrier(),
            wings(),
        ]
    }

    fn register_extra_scripts() {
        let mut registry = registered_scripts().clone();
        let carry = Script {
            static_flags: Some(StaticFlags {
                carrier: Some(true),
                ..StaticFlags::default()
            }),
            ..Script::default()
        };
        registry.insert(
            CARRIER.to_string(),
            CardScripts {
                base: carry.clone(),
                radiant: carry,
            },
        );
        let wings = Script {
            aura: Some(aura_hook(|args| {
                let controller = args.self_.controller;
                vec![AuraEntry {
                    applies: Box::new(move |card: &CardInstance| match card.zone {
                        Zone::Hand { player } => player == controller,
                        Zone::Field { row: Row::Units, .. } => card.controller == controller,
                        _ => false,
                    }),
                    mod_: StatMod {
                        keywords: Some(vec![Keyword::Flying]),
                        ..StatMod::default()
                    },
                }]
            })),
            ..Script::default()
        };
        registry.insert(
            WINGS.to_string(),
            CardScripts {
                base: wings.clone(),
                radiant: wings,
            },
        );
        register_scripts(registry);
    }

    /// p1 with 4 mana, p2's hero at 4; `main` gives the scorer its dry run.
    fn board(seed: &str, main: bool) -> GameState {
        let mut state = game(seed, &extra());
        register_extra_scripts();
        if main {
            state.phase = Phase::Main;
        }
        state.players.p1.mana.current = 4;
        state.players.p2.hero.health = 4;
        state
    }

    fn priority_of(state: &GameState, id: &str) -> ScorePriority {
        rank(state, P1, &no_options())
            .into_iter()
            .find(|entry| entry.def.id == id)
            .unwrap_or_else(|| panic!("{id} is not ranked"))
            .priority
    }

    fn edit(state: &mut GameState, card: &CardInstance, change: impl FnOnce(&mut CardInstance)) {
        change(find_instance_mut(state, &card.id).expect("the card is in play"));
    }

    #[test]
    fn a_plain_taunt_still_walls_the_scorers_charge_body() {
        for main in [false, true] {
            let mut state = board("charge-wall-plain", main);
            put(&mut state, TAUNT, slot(P2, Row::Units, 1));
            for charger in [CHARGER, FLYING_CHARGER, RANGED_CHARGER] {
                assert_ne!(
                    priority_of(&state, charger),
                    ScorePriority::Lethal,
                    "{charger}, main phase {main}"
                );
            }
        }
    }

    #[test]
    fn r3543002_an_evasive_taunt_does_not_wall_the_scorers_charge_lethal() {
        for main in [false, true] {
            let mut state = board("charge-wall-evasive", main);
            let taunt = put(&mut state, TAUNT, slot(P2, Row::Units, 1));
            edit(&mut state, &taunt, |card| {
                card.granted_keywords.push(json_as(json!({ "kind": "Evasive" })));
            });
            assert_eq!(
                priority_of(&state, CHARGER),
                ScorePriority::Lethal,
                "main phase {main}"
            );

            // A second, nameable Taunt walls it again.
            put(&mut state, TAUNT, slot(P2, Row::Units, 2));
            assert_ne!(
                priority_of(&state, CHARGER),
                ScorePriority::Lethal,
                "main phase {main}"
            );
        }
    }

    #[test]
    fn r446_a_carried_taunt_does_not_wall_the_scorers_charge_lethal() {
        for main in [false, true] {
            let mut state = board("charge-wall-carried", main);
            put(&mut state, CARRIER, slot(P2, Row::Backrow, 2));
            let rider = new_instance(
                &mut state,
                TAUNT,
                P2,
                Zone::Field {
                    player: P2,
                    row: Row::Backrow,
                    lane: 2,
                },
            );
            let mut carried = vec![None; 5];
            carried[1] = Some(rider.clone());
            state.players.p2.carried = Some(carried);
            assert!(
                jackioh_engine::zones::is_carried(&state, &rider),
                "the Taunt rides the carrier"
            );
            assert_eq!(
                priority_of(&state, CHARGER),
                ScorePriority::Lethal,
                "main phase {main}"
            );
        }
    }

    #[test]
    fn r783002_a_flying_taunt_walls_only_a_charge_body_that_can_reach_it() {
        for main in [false, true] {
            let mut state = board("charge-wall-flying", main);
            let flier = put(&mut state, FLYING_TAUNT, slot(P2, Row::Units, 1));
            edit(&mut state, &flier, |card| card.position = Some(Position::Atk));
            assert_eq!(
                priority_of(&state, CHARGER),
                ScorePriority::Lethal,
                "a plain body cannot attack it, main phase {main}"
            );
            for charger in [FLYING_CHARGER, RANGED_CHARGER] {
                assert_ne!(
                    priority_of(&state, charger),
                    ScorePriority::Lethal,
                    "{charger} may attack it, main phase {main}"
                );
            }

            // R783003: in Defense Position any body may attack it, so it walls all three.
            edit(&mut state, &flier, |card| card.position = Some(Position::Def));
            for charger in [CHARGER, FLYING_CHARGER, RANGED_CHARGER] {
                assert_ne!(
                    priority_of(&state, charger),
                    ScorePriority::Lethal,
                    "{charger} in Defense Position, main phase {main}"
                );
            }
        }
    }

    #[test]
    fn r1859007_a_lent_flying_lets_a_flying_taunt_wall_the_scorers_charge_body() {
        for main in [false, true] {
            let mut state = board("charge-wall-lent", main);
            let flier = put(&mut state, FLYING_TAUNT, slot(P2, Row::Units, 1));
            edit(&mut state, &flier, |card| card.position = Some(Position::Atk));
            state.players.p1.mods.push(PlayerModifier {
                id: "r1859007-wings".into(),
                expiry: ModifierExpiry::Never,
                kind: ModifierKind::UnitsHaveKeyword {
                    keyword: Keyword::Flying,
                    from_spell: None,
                },
            });
            assert_ne!(
                priority_of(&state, CHARGER),
                ScorePriority::Lethal,
                "the body lands Flying, main phase {main}"
            );

            // The enemy's lend gives p1's body nothing.
            let lend = state.players.p1.mods.pop().expect("the lend");
            state.players.p2.mods.push(lend);
            assert_eq!(
                priority_of(&state, CHARGER),
                ScorePriority::Lethal,
                "main phase {main}"
            );
        }
    }

    #[test]
    fn r1194000_an_own_auras_flying_lets_a_flying_taunt_wall_the_scorers_charge_body() {
        for main in [false, true] {
            let mut state = board("charge-wall-aura", main);
            let flier = put(&mut state, FLYING_TAUNT, slot(P2, Row::Units, 1));
            edit(&mut state, &flier, |card| card.position = Some(Position::Atk));
            put(&mut state, WINGS, slot(P1, Row::Backrow, 1));
            assert_ne!(
                priority_of(&state, CHARGER),
                ScorePriority::Lethal,
                "the body lands Flying, main phase {main}"
            );

            // The enemy's aura reaches only its own Units.
            let mut state = board("charge-wall-enemy-aura", main);
            let flier = put(&mut state, FLYING_TAUNT, slot(P2, Row::Units, 1));
            edit(&mut state, &flier, |card| card.position = Some(Position::Atk));
            put(&mut state, WINGS, slot(P2, Row::Backrow, 1));
            assert_eq!(
                priority_of(&state, CHARGER),
                ScorePriority::Lethal,
                "main phase {main}"
            );
        }
    }
}

/// R686 (#7231): the copy keeps a revealed Trap, aura and all.
mod r686_the_dry_run_reads_a_revealed_trap {
    use super::*;
    use jackioh_engine::effects::damage;

    /// C #88 Siphon Squad, its aura live once revealed.
    const SIPHON: &str = "classic-088";
    const FOUR: &str = "sco-siphoned-four";
    fn four() -> CardDef {
        def(
            "siphoned-four",
            json!({ "index": "23", "attack": 4, "health": 4 }),
        )
    }
    const BURN: &str = "sco-siphon-burn";
    const BURN_DAMAGE: i32 = 2;
    fn burn() -> CardDef {
        def(
            "siphon-burn",
            json!({ "index": "24", "cost": 1, "type": "Spell" }),
        )
    }

    /// p1's ready 4/4 vs p2's Siphon Squad in lane 1; p2 at 4 plus the burn.
    fn board(revealed: bool) -> GameState {
        clear_overrides();
        jackioh_cards::register_all();
        let siphon = registered_catalog()
            .get(SIPHON)
            .cloned()
            .expect("Siphon Squad is in the catalog");
        let siphon_scripts = registered_scripts()
            .get(SIPHON)
            .cloned()
            .expect("Siphon Squad has a script");
        let mut state = game("r686-siphon-lethal", &[siphon, four(), burn()]);
        let cry = Script {
            cry: Some(hook(|_ctx| {
                vec![damage(json_as(
                    json!({ "to": { "of": "enemyHero" }, "amount": BURN_DAMAGE }),
                ))]
            })),
            ..Script::default()
        };
        let mut scripts = registered_scripts().clone();
        scripts.insert(SIPHON.to_string(), siphon_scripts);
        scripts.insert(
            BURN.to_string(),
            CardScripts {
                base: cry.clone(),
                radiant: cry,
            },
        );
        register_scripts(scripts);
        state.phase = Phase::Main;
        state.players.p1.mana.current = 4;
        put(&mut state, FOUR, slot(P1, Row::Units, 1));
        let squad = put(&mut state, SIPHON, slot(P2, Row::Backrow, 1));
        assert_eq!(squad.face_up, None, "the Squad is set face-down");
        if revealed {
            state.players.p2.backrow[0]
                .as_mut()
                .expect("the Squad is in lane 1")
                .revealed = Some(true);
        }
        state.players.p2.hero.health = 4 + BURN_DAMAGE;
        state
    }

    fn burn_priority(state: &GameState) -> ScorePriority {
        rank(state, P1, &no_options())
            .into_iter()
            .find(|entry| entry.def.id == BURN)
            .expect("the burn is ranked")
            .priority
    }

    #[test]
    fn r686_a_revealed_siphon_squad_counts_in_the_dry_runs_lethal() {
        // Revealed, the aura is live on the real state: 4 − 2 × 1.
        let state = board(true);
        assert_eq!(projected_board_damage(&state, P1), 2);
        assert_ne!(burn_priority(&state), ScorePriority::Lethal);

        // Unrevealed (R1149000), the stand-in: the burn finishes.
        let state = board(false);
        assert_eq!(projected_board_damage(&state, P1), 4);
        assert_eq!(burn_priority(&state), ScorePriority::Lethal);
    }
}

/// R636 (issue #7232): each Windfury attack is a full attack, and an attack on a hero takes no strike back, so
/// the board's damage counts a hit per attack a Unit has left this turn, each its own entry in R5183000's
/// series; a Charge body whose face prints Windfury brings two.
mod r636_windfury_hits_in_the_scorer {
    use super::*;
    use crate::rules::fixtures::harness::live_mut;

    /// A 1-damage burn at the enemy hero that asks nothing, read whole by the dry run.
    const BURN: &str = "sco-burn";
    fn burn() -> CardDef {
        def("burn", json!({ "index": "16", "cost": 1, "type": "Spell" }))
    }
    /// A ready 3-Attack Windfury Unit.
    const WINDFURY: &str = "sco-windfury";
    fn windfury() -> CardDef {
        def(
            "windfury",
            json!({ "index": "17", "attack": 3, "health": 3, "keywords": [{ "kind": "Windfury" }] }),
        )
    }
    /// A plain 3-Attack Unit: the control.
    const THREE: &str = "sco-three";
    fn three() -> CardDef {
        def("three", json!({ "index": "18", "attack": 3, "health": 3 }))
    }
    /// Core #45 Deft Duelist's shape: a (2) 4/3 Charge, Deft; Radiant an 8/6 Charge, Deft, Windfury.
    const DUELIST: &str = "sco-duelist";
    fn duelist() -> CardDef {
        def(
            "duelist",
            json!({
                "index": "19",
                "cost": 2,
                "attack": 4,
                "health": 3,
                "keywords": [{ "kind": "Charge" }, { "kind": "Deft" }],
                "radiant": {
                    "attack": 8,
                    "health": 6,
                    "keywords": [{ "kind": "Charge" }, { "kind": "Deft" }, { "kind": "Windfury" }],
                },
            }),
        )
    }

    fn register_burn() {
        let script = Script {
            cry: Some(hook(|_ctx| {
                vec![jackioh_engine::effects::damage(json_as(
                    json!({ "to": { "of": "enemyHero" }, "amount": 1 }),
                ))]
            })),
            ..Script::default()
        };
        let mut scripts = registered_scripts().clone();
        scripts.insert(
            BURN.to_string(),
            CardScripts {
                base: script.clone(),
                radiant: script,
            },
        );
        register_scripts(scripts);
    }

    fn priority_of(state: &GameState, id: &str, options: &ScorerOptions) -> ScorePriority {
        rank(state, P1, options)
            .into_iter()
            .find(|entry| entry.def.id == id)
            .unwrap_or_else(|| panic!("{id} is not ranked"))
            .priority
    }

    #[test]
    fn r636_a_windfury_unit_counts_twice_in_the_boards_damage() {
        let mut state = game("r636-windfury-board", &[windfury(), three()]);
        let unit = put(&mut state, WINDFURY, slot(P1, Row::Units, 1));
        assert_eq!(projected_board_damage(&state, P1), 3 + 3);

        live_mut(&mut state, &unit.id).exertion.attacks = Some(1);
        assert_eq!(projected_board_damage(&state, P1), 3, "after its first attack");

        // A state written before `attacks` was kept reads `attacked` as one attack.
        let card = live_mut(&mut state, &unit.id);
        card.exertion.attacks = None;
        card.exertion.attacked = true;
        assert_eq!(projected_board_damage(&state, P1), 3);

        let card = live_mut(&mut state, &unit.id);
        card.exertion.attacks = Some(2);
        assert_eq!(projected_board_damage(&state, P1), 0, "both attacks spent");

        let mut plain = game("r636-plain-board", &[windfury(), three()]);
        put(&mut plain, THREE, slot(P1, Row::Units, 1));
        assert_eq!(projected_board_damage(&plain, P1), 3);
    }

    #[test]
    fn r636_r5183000_each_windfury_hit_wears_the_armor() {
        let mut state = game("r636-windfury-armor", &[windfury(), three()]);
        state.players.p2.hero.armor = 2;
        put(&mut state, WINDFURY, slot(P1, Row::Units, 1));
        // 3 − 2, then 3 − 1.
        assert_eq!(projected_board_damage(&state, P1), 1 + 2);

        let mut two = game("r636-two-plain-armor", &[windfury(), three()]);
        two.players.p2.hero.armor = 2;
        put(&mut two, THREE, slot(P1, Row::Units, 1));
        put(&mut two, THREE, slot(P1, Row::Units, 2));
        assert_eq!(
            projected_board_damage(&two, P1),
            projected_board_damage(&state, P1),
            "two hits of one Unit wear it as two Units' hits do"
        );
    }

    #[test]
    fn r636_a_windfury_board_makes_a_burn_lethal_for_zephrys() {
        let at = |health: i32| {
            let mut state = game("r636-burn", &[burn(), windfury()]);
            register_burn();
            state.phase = Phase::Main;
            put(&mut state, WINDFURY, slot(P1, Row::Units, 1));
            state.players.p1.mana.current = 1;
            state.players.p2.hero.health = health;
            state
        };
        // 1 from the burn, then 3 and 3.
        assert_eq!(priority_of(&at(7), BURN, &no_options()), ScorePriority::Lethal);
        assert_ne!(priority_of(&at(8), BURN, &no_options()), ScorePriority::Lethal);
    }

    #[test]
    fn r636_a_charge_windfury_body_counts_two_hits() {
        for main in [false, true] {
            // No dry run: the printed face is read; in the main phase the dry run plays it.
            let at = |health: i32| {
                let mut state = game("r636-charge-windfury", &[duelist()]);
                if main {
                    state.phase = Phase::Main;
                }
                state.players.p1.mana.current = 2;
                state.players.p2.hero.health = health;
                state
            };
            // Radiant: 8 and 8.
            assert_eq!(
                priority_of(&at(16), DUELIST, &radiant_picks()),
                ScorePriority::Lethal,
                "Radiant at 16, main phase {main}"
            );
            assert_ne!(
                priority_of(&at(17), DUELIST, &radiant_picks()),
                ScorePriority::Lethal,
                "Radiant at 17, main phase {main}"
            );
            // The base face prints no Windfury: one hit of 4.
            assert_eq!(
                priority_of(&at(4), DUELIST, &no_options()),
                ScorePriority::Lethal,
                "base at 4, main phase {main}"
            );
            assert_ne!(
                priority_of(&at(5), DUELIST, &no_options()),
                ScorePriority::Lethal,
                "base at 5, main phase {main}"
            );
        }
    }
}
