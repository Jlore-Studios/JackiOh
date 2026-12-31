//! R7321001, R7320001: a card handed below its printed cost is ranked at its play and priced at its set cost.
//! R9124000: one that costs more than the seat's crystals can reach counts for less.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, close, register_cards};

const CRAFT: &str = "core-099";
const OLIVIAN: &str = "stinkyscape-004";
/// A 4-cost 7/7 with Armor 7: printed 4, nothing in its text reads its cost.
const SEVEN: &str = "core-025";
/// Core #100 Ceaseless Void: printed far past `hand_cost_cap`.
const VOID: &str = "core-100";
const INERT: &str = "stand-in (9) 1/1";
const TWO_THREE: &str = "stand-in (2) 3/3";
const TWO_TWO: &str = "stand-in (2) 2/2";
const ONE_TWO: &str = "stand-in (1) 2/2";

fn library() -> Value {
    json!([INERT, INERT, INERT, INERT, INERT, INERT])
}

fn board(seed: &str, hand: &[&str], library: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": seed, "active": AI, "turn": 9,
        "p1": { "hand": hand, "mana": MAX_MANA, "library": library },
        "p2": {
            "hand": ["core-011", "core-005", "core-008"],
            "field": ["core-011", "stand-in (3) 6/6"],
            "library": [INERT, INERT, INERT],
        },
    }))
    .state()
    .clone()
}

/// The def ids of the AI's turn's plays from its starting hand, and how many plays of cards it did not hold.
fn turn_plays(start: &GameState, seed: &str) -> (Vec<String>, usize) {
    let mut options = AiOptions::with_budget(create_rng(seed, 0), AI_BUDGET);
    let turn = play_ai_turn(start, AI, &mut options);
    let mut held = Vec::new();
    let mut new = 0;
    for decision in &turn.decisions {
        if let ActionBody::Play { instance_id, .. } = &decision.action {
            match start.players[AI].hand.iter().find(|card| card.id == *instance_id) {
                Some(card) => held.push(card.def_id.clone()),
                None => new += 1,
            }
        }
    }
    (held, new)
}

mod a_set_cost_is_priced_in_hand_r7320001 {
    use super::*;

    fn with_set_cost(state: &GameState, cost: Option<i32>) -> GameState {
        let mut next = state.clone();
        next.players[AI].hand[0].cost_override = cost;
        next
    }

    fn gain(state: &GameState, cost: i32, w: &EvalWeights) -> f64 {
        evaluate(&with_set_cost(state, Some(cost)), AI, NextSwing::Enemy, w)
            - evaluate(&with_set_cost(state, None), AI, NextSwing::Enemy, w)
    }

    #[test]
    fn r7320001_a_card_set_below_its_printed_cost_reads_cheaper_by_the_cost_mod_weight() {
        let state = board("r7320001-hand", &[SEVEN], library());
        let delta = AI_EVAL.hand_cost_delta;
        close(gain(&state, 0, &AI_EVAL), delta * 4.0);
        close(gain(&state, 3, &AI_EVAL), delta);
        close(gain(&state, 4, &AI_EVAL), 0.0);
        close(gain(&state, 6, &AI_EVAL), -delta * 2.0);
        close(gain(&state, 9, &AI_EVAL), -delta * (AI_EVAL.hand_cost_cap - 4.0));
        let mut modded = with_set_cost(&state, Some(0));
        modded.players[AI].hand[0].cost_mod = 1;
        close(
            evaluate(&modded, AI, NextSwing::Enemy, &AI_EVAL)
                - evaluate(&with_set_cost(&state, None), AI, NextSwing::Enemy, &AI_EVAL),
            delta * 3.0,
        );
    }

    #[test]
    fn r7320001_a_set_cost_counts_within_the_hand_cost_cap_and_never_in_the_greedy_baseline() {
        let void = board("r7320001-void", &[VOID], library());
        let printed = printed_cost(&void, &void.players[AI].hand[0]);
        assert!(f64::from(printed) > AI_EVAL.hand_cost_cap, "{printed}");
        // Printed, it is past the seat's reach and its cost counts nothing (R9124000).
        close(
            gain(&void, 0, &AI_EVAL),
            (AI_EVAL.hand_cost_delta + AI_EVAL.hand_per_cost) * AI_EVAL.hand_cost_cap,
        );
        let seven = board("r7320001-greedy", &[SEVEN], library());
        close(gain(&seven, 0, &GREEDY_EVAL), 0.0);
    }

    /// Ceaseless Void, printed (100), handed at (0): read past the cap it was hoarded.
    #[test]
    fn r7320001_a_card_set_to_zero_far_past_the_cap_is_played_rather_than_hoarded() {
        register_cards();
        for (name, field) in [("empty", json!([])), ("small", json!([TWO_TWO]))] {
            let mut start = scenario(json!({
                "seed": format!("r7320001-void-{name}"), "active": AI, "turn": 9,
                "p1": { "hand": [VOID], "mana": 4, "library": library() },
                "p2": { "hand": ["core-011", "core-005", "core-008"], "field": field, "library": [INERT, INERT, INERT] },
            }))
            .state()
            .clone();
            start.players[AI].hand[0].cost_override = Some(0);
            for decision in 1..=2 {
                let seed = format!("r7320001-void-{name}-{decision}");
                let (held, _) = turn_plays(&start, &seed);
                assert!(held.iter().any(|id| id == VOID), "{seed}: {held:?}");
            }
        }
    }
}

mod a_card_handed_below_its_printed_cost_is_played_on_r7321001 {
    use super::*;

    /// Of 8 turns, each its own roll of Craft a Card's Discovers (R380). With the pool rotated 0 to 7 places the
    /// cast led and one card not held was played in 6 to 8; ranked held, in none.
    const CRAFT_DEALS: usize = 8;
    const CRAFT_PLAYS: usize = 5;
    /// Of 12 such deals; 7 to 12 with the pool rotated 0 to 7 places, none ranked held.
    const NARROW_DEALS: usize = 12;
    const NARROW_PLAYS: usize = 5;

    fn craft_board(deal: usize) -> GameState {
        board(
            &format!("r7321001-craft-{deal}"),
            &[CRAFT, TWO_THREE, TWO_THREE, ONE_TWO],
            library(),
        )
    }

    #[test]
    fn r7321001_the_ai_casts_craft_a_card_over_two_units_and_plays_the_fused_card() {
        let turns: Vec<(Vec<String>, usize)> = (1..=CRAFT_DEALS)
            .map(|deal| turn_plays(&craft_board(deal), &format!("r7321001-craft-{deal}-turn")))
            .collect();
        let plays = turns
            .iter()
            .filter(|(held, new)| held.first().map(String::as_str) == Some(CRAFT) && *new == 1)
            .count();
        assert!(
            plays >= CRAFT_PLAYS,
            "{plays} cast it first and play the fused card: {turns:?}"
        );
    }

    /// Whether some line of a one-wide beam opens with Craft a Card and plays a card the seat did not hold.
    fn narrow_beam_plays_the_fused_card(start: &GameState) -> bool {
        let hand = &start.players[AI].hand;
        let narrow = SearchBudget {
            beam_width: 1,
            ..AI_BUDGET
        };
        let counter = create_node_counter(AI_BUDGET.nodes, None);
        let played = |action: &ActionBody| match action {
            ActionBody::Play { instance_id, .. } => Some(instance_id.clone()),
            _ => None,
        };
        beam_search(start, AI, &counter, narrow, Prices::NONE)
            .iter()
            .any(|line| {
                line.actions.first().and_then(played).as_ref() == Some(&hand[0].id)
                    && line
                        .actions
                        .iter()
                        .skip(1)
                        .filter_map(played)
                        .any(|id| hand.iter().all(|card| card.id != id))
            })
    }

    #[test]
    fn r7321001_a_beam_one_line_wide_plays_on_from_craft_a_card_past_its_discovers() {
        let plays = (1..=NARROW_DEALS)
            .filter(|deal| narrow_beam_plays_the_fused_card(&craft_board(*deal)))
            .count();
        assert!(
            plays >= NARROW_PLAYS,
            "{plays} of {NARROW_DEALS} deals play the fused card"
        );
    }

    /// R4595000: the sets these deals were cut against, before Vainglorious shipped.
    const DEALT_SETS: [SetName; 10] = [
        SetName::Core,
        SetName::Classic,
        SetName::ClassicPlus,
        SetName::Meditative,
        SetName::MeditativePlus,
        SetName::Stinkyscape,
        SetName::TrainingGrounds,
        SetName::StinkyscapePlus,
        SetName::FelinorsVsHumans,
        SetName::StinkyscapePlusPlus,
    ];

    /// Of 16 turns; the Terminus card is a roll (R380). With its pool rotated 0 to 4 places the cast led 11
    /// to 14, and 6 to 8 ranked held.
    const OLIVIAN_LEADS: usize = 10;

    #[test]
    fn r7321001_the_ai_casts_olivian_expanse_from_an_empty_deck_over_two_units() {
        let mut leads = 0;
        let mut others = Vec::new();
        for deal in 2..=9 {
            let board_seed = format!("r7321001-olivian-{deal}");
            let mut start = board(&board_seed, &[OLIVIAN, TWO_THREE, TWO_TWO], json!([]));
            for player in PLAYER_IDS {
                start.players[player].deck_sets = Some(DEALT_SETS.to_vec());
            }
            for decision in 1..=2 {
                let seed = format!("{board_seed}-{decision}");
                let (held, _) = turn_plays(&start, &seed);
                if held.first().map(String::as_str) == Some(OLIVIAN) {
                    leads += 1;
                } else {
                    others.push(format!("{seed}: {held:?}"));
                }
                if leads == OLIVIAN_LEADS {
                    return;
                }
            }
        }
        panic!("the cast led {leads} turns, not {OLIVIAN_LEADS}: {others:?}");
    }

    #[test]
    fn r7321001_the_ai_holds_olivian_expanse_while_its_terminus_card_costs_its_printed_four() {
        let start = board("r7321001-olivian-held", &[OLIVIAN, TWO_THREE, TWO_TWO], library());
        for seed in ["r7321001-olivian-held-1", "r7321001-olivian-held-2"] {
            let (held, new) = turn_plays(&start, seed);
            assert!(!held.iter().any(|id| id == OLIVIAN), "{seed}: {held:?}");
            assert_eq!(new, 0, "{seed}: {held:?}");
        }
    }
}

mod a_hand_card_past_the_seats_reach_counts_less_r9124000 {
    use super::super::support::{HUMAN, act, ai_options, card_by_id, det};
    use super::*;

    /// VG #215.5 Permafrost, (10), (1) less at each of its holder's turn ends.
    const PERMAFROST: &str = "vainglorious-215-5";
    const DRONE_CORE_IX: &str = "stinkyscape-035";
    /// FvH #16.1 Travertine Stack, (9999), Cast on Discard.
    const TRAVERTINE_STACK: &str = "felinorsvshumans-016-1";
    /// Core #24 Efficiency Dividend, X.
    const EFFICIENCY_DIVIDEND: &str = "core-024";
    /// Classic #60 Pile On, (6), Tradable.
    const PILE_ON: &str = "classic-060";
    /// Meditative #74 Montaña Giant, (8), (1) less for each card in its holder's hand.
    const GIANT: &str = "meditative-074";
    /// IA #58 Overclocked Core: its holder's Spells cost (1) less.
    const OVERCLOCKED_CORE: &str = "infiniteassault-058";
    const NINE_SPELL: &str = "stand-in (9) Spell";
    const TWO_SPELL: &str = "stand-in (2) Spell";
    /// (1) Spell: discard a card of your choice.
    const DISCARD_ONE: &str = "ai-test-discard-one";
    const STEP: &str = "discard-one";
    /// Cards both seats can play, so no turn passes by itself (R82) before the held card would be played.
    const PLAYABLE: [&str; 6] = [
        "core-008", "core-011", "core-008", "core-011", "core-008", "core-011",
    ];
    const BLIND: EvalWeights = EvalWeights {
        hand_cost_reach: false,
        ..AI_EVAL
    };

    fn holding(hand: &[&str]) -> GameState {
        board("r9124000", hand, library())
    }

    fn score(state: &GameState, w: &EvalWeights) -> f64 {
        evaluate(state, AI, NextSwing::Enemy, w)
    }

    /// What the reach takes off the seat's hand.
    fn taken(state: &GameState) -> f64 {
        score(state, &BLIND) - score(state, &AI_EVAL)
    }

    fn hand_worth(state: &GameState, w: &EvalWeights) -> f64 {
        let mut empty = state.clone();
        empty.players[AI].hand.clear();
        score(state, w) - score(&empty, w)
    }

    fn permafrost_at(cost: i32) -> GameState {
        let mut state = holding(&[PERMAFROST]);
        state.players[AI].hand[0].cost_mod = cost - 10;
        state
    }

    #[test]
    fn r9124000_r9280009_permafrost_counts_less_than_a_two_drop_and_each_thaw_raises_it() {
        let two = hand_worth(&holding(&[TWO_SPELL]), &AI_EVAL);
        close(two, 1.6);
        let prices = [
            (10, 1.0),
            (9, 1.3),
            (8, 1.6),
            (7, 1.9),
            (6, 2.2),
            // Within reach the whole discount counts, as it did.
            (5, 5.3),
            (4, 5.8),
        ];
        let mut last = 0.0;
        for (cost, price) in prices {
            let worth = hand_worth(&permafrost_at(cost), &AI_EVAL);
            close(worth, price);
            assert!(worth > last, "({cost}) counts {worth}, {last} before its thaw");
            assert!(
                cost < 9 || worth < two,
                "({cost}) counts {worth}, a (2) card {two}"
            );
            last = worth;
        }
        close(
            hand_worth(&permafrost_at(11), &AI_EVAL),
            1.0 - AI_EVAL.hand_cost_delta,
        );
    }

    #[test]
    fn r9124000_a_hand_within_reach_scores_as_before() {
        let within = holding(&[
            "stand-in (0) Spell",
            "stand-in (1) Spell",
            TWO_SPELL,
            "stand-in (3) Spell",
            SEVEN,
            "stand-in (5) Spell",
        ]);
        assert_eq!(taken(&within), 0.0);
        // A hike past the reach is `price_shift`'s alone.
        for hike in [1, 5] {
            let mut hiked = holding(&[SEVEN]);
            hiked.players[AI].hand[0].cost_mod = hike;
            assert_eq!(taken(&hiked), 0.0, "+{hike}");
            hiked.players[AI].hand[0].cost_mod = 0;
            hiked.players[AI].hand[0].cost_override = Some(4 + hike);
            assert_eq!(taken(&hiked), 0.0, "set to {}", 4 + hike);
        }
        // Early on, a card the seat's crystals will grow to.
        let mut early = holding(&[SEVEN]);
        early.players[AI].mana.max = 1;
        assert_eq!(taken(&early), 0.0);

        let mut seven = holding(&["stand-in (7) Spell"]);
        assert!(taken(&seven) > 0.0);
        seven.players[AI].mana.max = 7;
        assert_eq!(taken(&seven), 0.0, "a maximum of 7");
        // R9280009: one crystal past the reach, and one the reach leaves of its (6).
        let six = holding(&["stand-in (6) Spell"]);
        close(taken(&six), 2.0 * AI_EVAL.hand_per_cost);
        let mut raised = six.clone();
        raised.players[AI].mana_cap_bonus = Some(1);
        assert_eq!(taken(&raised), 0.0, "a raised cap");
        let mut rider = six;
        rider.players[AI].mana.next_turn_mod = 1;
        assert_eq!(taken(&rider), 0.0, "the next refresh pays");

        assert!(taken(&holding(&[GIANT])) > 0.0);
        let cheap = holding(&[GIANT, TWO_SPELL, TWO_SPELL, TWO_SPELL, TWO_SPELL]);
        assert_eq!(taken(&cheap), 0.0, "its own text brings it within reach");
    }

    #[test]
    fn r9124000_a_price_aura_counts_only_once_it_makes_the_card_castable() {
        let under_core = |id: &str| {
            let mut state = holding(&[id]);
            state.players[AI].units[0] = scenario(json!({
                "seed": "r9124000-core", "active": AI, "turn": 9, "p1": { "field": [OVERCLOCKED_CORE] },
            }))
            .state()
            .players[AI]
                .units[0]
                .clone();
            let price = effective_cost(&state, &state.players[AI].hand[0], CostOptions::default());
            (state, price)
        };
        let (nine, price) = under_core(NINE_SPELL);
        assert_eq!(price, 8, "the Aura reaches it");
        close(taken(&nine), taken(&holding(&[NINE_SPELL])));
        let (six, price) = under_core("stand-in (6) Spell");
        assert_eq!(price, MAX_MANA, "castable");
        assert_eq!(taken(&six), 0.0);
    }

    #[test]
    fn r9124000_float_cast_on_discard_x_cost_and_dead_tradable_cards_keep_their_price() {
        for id in [DRONE_CORE_IX, TRAVERTINE_STACK, EFFICIENCY_DIVIDEND, PILE_ON] {
            assert_eq!(taken(&holding(&[id])), 0.0, "{id}");
        }
        let pile_on = holding(&[PILE_ON]);
        assert!(dead_in_hand(&pile_on, AI, &pile_on.players[AI].hand[0]));
    }

    #[test]
    fn r9124000_only_the_seats_own_hand_reads_the_reach() {
        let mut seen = holding(&[TWO_SPELL]);
        let nine = holding(&[NINE_SPELL]).players[AI].hand[0].clone();
        let enemy = &mut seen.players[HUMAN];
        enemy.hand[0].def_id = nine.def_id.clone();
        enemy.revealed_hand_cards = Some(vec![enemy.hand[0].id.clone()]);
        let world = det(&redact(&seen, AI), AI, &mut create_rng("r9124000-seen", 0));
        let on = EvalWeights {
            seen_hand_read: true,
            ..AI_EVAL
        };
        let off = EvalWeights {
            seen_hand_read: true,
            ..BLIND
        };
        assert!(
            world.players[HUMAN]
                .hand
                .iter()
                .any(|card| card.def_id == nine.def_id)
        );
        assert_ne!(
            score(&world, &on),
            score(&world, &AI_EVAL),
            "the seen card is priced"
        );
        assert_eq!(score(&world, &on), score(&world, &off));

        let mut marked = holding(&[TWO_SPELL]);
        let unmarked = score(&marked, &AI_EVAL);
        assert_eq!(
            marked.players[AI].library[0].def_id,
            holding(&[INERT]).players[AI].hand[0].def_id
        );
        marked.players[AI].library[0].cost_mod = -1;
        assert!(score(&marked, &AI_EVAL) > unmarked, "the mark is priced");
        assert_eq!(taken(&marked), 0.0);
    }

    #[test]
    fn r9124000_the_greedy_baseline_reads_no_reach() {
        let ten = hand_worth(&holding(&[PERMAFROST]), &GREEDY_EVAL);
        let six = hand_worth(&holding(&["stand-in (6) Spell"]), &GREEDY_EVAL);
        close(ten, 2.8);
        close(ten, six);
    }

    fn install_discard_one() {
        register_cards();
        let face = json!({ "keywords": [], "text": DISCARD_ONE });
        let def: CardDef = json_as(json!({
            "id": DISCARD_ONE, "index": DISCARD_ONE, "name": "Discard One (AI test)", "set": "Boss",
            "type": "Spell", "tags": [], "rarity": "Common", "token": false, "cost": 1,
            "base": face, "radiant": face,
        }));
        let mut catalog = (*jackioh_cards::CATALOG).clone();
        catalog.insert(def.id.clone(), def);
        register_catalog_as(catalog, jackioh_cards::catalog_version());
        let mut script = Script {
            cry: Some(hook(|_ctx| {
                vec![effects::choose_from_hand(effects::ChooseFromHandArgs {
                    step: STEP.to_string(),
                    count: Some(1),
                    ..Default::default()
                })]
            })),
            ..Script::default()
        };
        script.resume.insert(
            STEP,
            hook(|_ctx| {
                vec![effects::discard(json_as(
                    json!({ "target": { "of": "chosen", "index": 0 } }),
                ))]
            }),
        );
        let mut scripts = jackioh_cards::scripts_of();
        scripts.insert(
            DISCARD_ONE.to_string(),
            CardScripts {
                base: script.clone(),
                radiant: script,
            },
        );
        register_scripts(scripts);
    }

    /// The discard takes its last crystal, so it plays neither card this turn.
    #[test]
    fn r9124000_the_ai_discards_the_card_it_cannot_afford() {
        for seed in ["r9124000-discard-1", "r9124000-discard-2", "r9124000-discard-3"] {
            install_discard_one();
            let start = scenario(json!({
                "seed": seed, "active": AI, "turn": 9,
                "p1": { "hand": [DISCARD_ONE, NINE_SPELL, TWO_THREE], "mana": 1, "library": PLAYABLE },
                "p2": { "hand": [TWO_TWO], "library": PLAYABLE },
            }))
            .state()
            .clone();
            let spell = start.players[AI].hand[0].id.clone();
            let nine = start.players[AI].hand[1].id.clone();
            let play = legal_actions(&start, AI)
                .into_iter()
                .find(
                    |action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == spell),
                )
                .expect("the discard is castable");
            let mut state = act(&start, AI, &play);
            assert!(state.pending.is_some(), "{seed}: a card to choose");
            let mut options = ai_options(seed, AI_BUDGET);
            while state.pending.is_some() {
                let decision = decide(&state, AI, &mut options).expect("an answer");
                state = act(&state, AI, &decision.action);
            }
            let gone = card_by_id(&state, &nine).expect("the (9) card");
            assert!(
                matches!(gone.zone, Zone::Graveyard { .. }),
                "{seed}: kept the (9) card, {:?}",
                state.players[AI].hand
            );
        }
    }
}
