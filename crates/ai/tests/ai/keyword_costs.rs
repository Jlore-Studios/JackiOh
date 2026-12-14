//! R5223001: what the Felinors vs Humans set's three keywords are worth to the evaluation. `unit_worth`
//! takes `AI_EVAL.keyword.fragile` of a `health` point's worth for each point a Fragile unit holds past
//! its first (R5236010: any damaging hit destroys it), none on an Indestructible one (R69); and
//! `AI_EVAL.keyword.unlucky`, Lucky's worth negated, for each Unlucky entry, as `lucky` is counted
//! (R5236020). Durability takes no weight: the evaluation prices one use of an Activate (R2564000), only
//! while a use is left (`durability_left`, R5236000). `GREEDY_EVAL` gives the two weights nothing, so the
//! §9.9 gates keep their yardstick. The cards: Mr. Vanilla (Core #8), Meditative #102 Catboy Maid SSR+
//! (Lucky 1) and FvH #80 Support Chinook (Durability 3, two Activates).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, close, register_cards, unit};

const VANILLA: &str = "core-008";
const CATBOY: &str = "meditative-102";
const CHINOOK: &str = "felinorsvshumans-080";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA];

fn board(p1: Value, p2: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "ai-keyword-costs",
        "p1": { "field": p1, "library": LIBRARY },
        "p2": { "field": p2, "library": LIBRARY },
    }))
    .state()
    .clone()
}

fn granted(state: &GameState, player: PlayerId, def_id: &str, keywords: &[Keyword]) -> GameState {
    let mut out = state.clone();
    let id = unit(&out, player, def_id).id.clone();
    find_instance_mut(&mut out, &id)
        .expect("the unit")
        .granted_keywords
        .extend(keywords.iter().cloned());
    out
}

fn worth(state: &GameState, player: PlayerId, def_id: &str, prices: &Prices) -> f64 {
    unit_worth(state, unit(state, player, def_id), &AI_EVAL, prices)
}

fn scored(state: &GameState, prices: &Prices) -> f64 {
    evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, prices)
}

#[test]
fn r5223001_the_table_names_fragile_and_unlucky_and_the_frozen_baseline_gives_them_nothing() {
    for (kind, weight) in [
        (KeywordKind::Fragile, AI_EVAL.keyword.fragile),
        (KeywordKind::Unlucky, AI_EVAL.keyword.unlucky),
    ] {
        assert_eq!(AI_EVAL.keyword.of(kind), Some(weight), "{kind:?}");
        assert!(weight < 0.0, "{kind:?} is a cost");
        assert_eq!(GREEDY_EVAL.keyword.of(kind), Some(0.0), "{kind:?}");
    }
    close(AI_EVAL.keyword.unlucky, -AI_EVAL.keyword.lucky);
    assert_eq!(AI_EVAL.keyword.of(KeywordKind::Durability), None);
}

mod fragile {
    use super::*;

    fn vanillas(health: i32, fragile: Option<PlayerId>) -> GameState {
        let body = json!({ "def": VANILLA, "statsOverride": { "attack": 4, "health": health } });
        let state = board(json!([body]), json!([body]));
        match fragile {
            Some(player) => granted(&state, player, VANILLA, &[Keyword::Fragile]),
            None => state,
        }
    }

    #[test]
    fn r5223001_a_fragile_unit_counts_none_of_its_health_past_its_first_point() {
        for (health, points) in [(1, 0.0), (4, 3.0), (8, 7.0)] {
            let plain = vanillas(health, None);
            let fragile = vanillas(health, Some(AI));
            close(
                worth(&fragile, AI, VANILLA, Prices::NONE) - worth(&plain, AI, VANILLA, Prices::NONE),
                AI_EVAL.keyword.fragile * AI_EVAL.health * points,
            );
        }
        let fragile = vanillas(8, Some(AI));
        assert!(
            worth(&fragile, AI, VANILLA, Prices::NONE)
                >= worth(&vanillas(1, None), AI, VANILLA, Prices::NONE),
            "never less than the body of an X/1"
        );
    }

    /// R3822000: Burn 7 on the AI's Fragile `attack`/`health` Mr. Vanilla, its worth, and the same unit's
    /// with no counter but the Attack the Burn takes kept off (R7203001).
    fn burning(attack: i32, health: i32) -> (Scenario, f64, f64) {
        register_cards();
        let body = json!({
            "def": VANILLA,
            "statsOverride": { "attack": attack, "health": health },
            "counters": { "burn": 7 },
        });
        let mut s = scenario(json!({
            "seed": "ai-keyword-costs-burn",
            "p1": { "field": [body], "library": LIBRARY },
            "p2": { "library": LIBRARY },
        }));
        let id = unit(s.state(), AI, VANILLA).id.clone();
        s.card_mut(id.as_str()).granted_keywords.push(Keyword::Fragile);
        let card = unit(s.state(), AI, VANILLA).clone();
        let mut clean = card.clone();
        clean.buffs.attack -= clean.counters.burn.take().unwrap_or(0);
        let worth = unit_worth(s.state(), &card, &AI_EVAL, Prices::NONE);
        let clean = unit_worth(s.state(), &clean, &AI_EVAL, Prices::NONE);
        (s, worth, clean)
    }

    /// The Burn's tick destroys a Fragile unit whatever its health (R5236010) and the worth counts one
    /// point of it, so the tick takes that point only: a Fragile 4/8 under Burn 7 is worth a Fragile 4/1.
    #[test]
    fn r5223001_a_tick_takes_no_more_of_a_fragile_unit_than_the_health_its_worth_counts() {
        let (a, d, hp) = (AI_EVAL.unit_affliction, AI_EVAL.unit_doomed, AI_EVAL.health);
        let (_, small, _) = burning(4, 1);
        for (attack, health) in [(4, 4), (4, 8), (0, 8)] {
            let (mut s, worth, clean) = burning(attack, health);
            close(worth, (clean - a * hp) * (1.0 - d));
            if attack == 4 {
                close(worth, small);
            }
            assert!(worth > 0.0, "{attack}/{health}: {worth}");
            let id = unit(s.state(), AI, VANILLA).id.clone();
            s.end_turn().expect_in_zone(id.as_str(), "graveyard");
        }
    }

    #[test]
    fn r5223001_fragile_costs_an_indestructible_unit_nothing() {
        let plain = granted(&vanillas(4, None), AI, VANILLA, &[Keyword::Indestructible]);
        let fragile = granted(&plain, AI, VANILLA, &[Keyword::Fragile]);
        close(
            worth(&fragile, AI, VANILLA, Prices::NONE),
            worth(&plain, AI, VANILLA, Prices::NONE),
        );
    }

    /// Of two boards alike but for a Fragile Mr. Vanilla, the AI prefers it the enemy's.
    #[test]
    fn r5223001_the_ai_prefers_the_board_whose_fragile_unit_is_the_enemys() {
        let even = vanillas(4, None);
        let own = vanillas(4, Some(AI));
        let enemy = vanillas(4, Some(HUMAN));
        let cost = -AI_EVAL.keyword.fragile * AI_EVAL.health * 3.0;
        close(scored(&even, Prices::NONE) - scored(&own, Prices::NONE), cost);
        close(scored(&enemy, Prices::NONE) - scored(&even, Prices::NONE), cost);
        for state in [&own, &enemy] {
            close(
                evaluate(state, AI, NextSwing::Enemy, &GREEDY_EVAL),
                evaluate(&even, AI, NextSwing::Enemy, &GREEDY_EVAL),
            );
        }
    }
}

mod unlucky {
    use super::*;

    fn maids(unlucky: Option<(PlayerId, i32)>) -> GameState {
        let state = board(json!([CATBOY]), json!([CATBOY]));
        match unlucky {
            Some((player, n)) => granted(&state, player, CATBOY, &[Keyword::Unlucky { n }]),
            None => state,
        }
    }

    /// R5236020: Lucky 1 and Unlucky 1 roll as no luck at all, and their worths cancel.
    #[test]
    fn r5223001_lucky_1_and_unlucky_1_count_as_no_luck() {
        let lucky = maids(None);
        for n in [1, 2] {
            let unlucky = maids(Some((AI, n)));
            close(
                worth(&unlucky, AI, CATBOY, Prices::NONE),
                worth(&lucky, AI, CATBOY, Prices::NONE) - AI_EVAL.keyword.lucky,
            );
            assert_eq!(lucky_on(&unlucky, unit(&unlucky, AI, CATBOY)), 1 - n);
        }
    }

    /// Of two boards alike but for an Unlucky Maid, the AI prefers it the enemy's.
    #[test]
    fn r5223001_the_ai_prefers_the_board_whose_unlucky_card_is_the_enemys() {
        let even = maids(None);
        let own = maids(Some((AI, 1)));
        let enemy = maids(Some((HUMAN, 1)));
        let cost = -AI_EVAL.keyword.unlucky;
        close(scored(&even, Prices::NONE) - scored(&own, Prices::NONE), cost);
        close(scored(&enemy, Prices::NONE) - scored(&even, Prices::NONE), cost);
        for state in [&own, &enemy] {
            close(
                evaluate(state, AI, NextSwing::Enemy, &GREEDY_EVAL),
                evaluate(&even, AI, NextSwing::Enemy, &GREEDY_EVAL),
            );
        }
    }
}

mod durability {
    use super::*;

    fn chinooks() -> (GameState, GameState) {
        let fresh = board(json!([CHINOOK]), json!([VANILLA]));
        let mut spent = fresh.clone();
        let id = unit(&spent, AI, CHINOOK).id.clone();
        find_instance_mut(&mut spent, &id)
            .expect("the Chinook")
            .durability_spent = Some(3);
        (fresh, spent)
    }

    fn priced(fresh: &GameState) -> Prices {
        let counter = create_node_counter(AI_BUDGET.nodes, None);
        Prices {
            activations: activation_prices(fresh, AI, &counter),
            ..Prices::default()
        }
    }

    /// R5236000: a Unit whose Durability is spent stands on, its Activate refused, so it reads no use and is
    /// worth less than the fresh Chinook by the use's share.
    #[test]
    fn r5223001_a_unit_whose_durability_is_spent_reads_no_use_of_its_activate() {
        let (fresh, spent) = chinooks();
        let prices = priced(&fresh);
        let price = prices
            .activations
            .iter()
            .find(|entry| entry.def_id == CHINOOK)
            .map(|entry| entry.price)
            .expect("the Chinook's Activate is priced");
        assert!(price > 0.0, "{price}");
        close(
            worth(&spent, AI, CHINOOK, &prices),
            worth(&spent, AI, CHINOOK, Prices::NONE),
        );
        close(
            worth(&fresh, AI, CHINOOK, &prices) - worth(&spent, AI, CHINOOK, &prices),
            AI_EVAL.activation * price,
        );
        assert!(scored(&fresh, &prices) > scored(&spent, &prices));

        let activates = |state: &GameState| {
            let id = unit(state, AI, CHINOOK).id.clone();
            legal_actions(state, AI)
                .into_iter()
                .any(|action| matches!(action, ActionBody::Activate { instance_id, .. } if instance_id == id))
        };
        assert!(activates(&fresh));
        assert!(!activates(&spent));
    }
}
