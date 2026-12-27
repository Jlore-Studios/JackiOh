//! Vainglorious's Credits, more (E20, #7769; R7769000 to R7769005, R8974001) on `vg-credits-` fixtures.

use jackioh_engine::effects::{
    self, AddMarketSetArgs, GainMarketCreditsArgs, RerollMarketArgs, add_market_set, gain_market_credits,
    reroll_market,
};
use jackioh_engine::market_auras::{
    CreditsTo, MarketShape, credits_at_turn_start, credits_per_kill, destroyer_as_it_is_now, destroyer_of,
    gained_other_resource, gains_watched, is_item, market_sets_of, market_shape_for,
};
use jackioh_engine::marketplace::{market_card_price, roll_offers, tuned_price};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::golden::{events_text, view_texts};
use jackioh_engine::testkit::*;
use jackioh_engine::view_for::view_for;

use crate::rules::fixtures::harness::{both, run_effect, setup_catalog};

const BONUS: &str = "vg-credits-bonus";
const TURN: &str = "vg-credits-turn";
const TURN_OWN: &str = "vg-credits-turn-own";
const KILL: &str = "vg-credits-kill";
const SHOP: &str = "vg-credits-shop";
const SHOP_OWN: &str = "vg-credits-shop-own";
const ITEM_A: &str = "vg-credits-item-a";
const ITEM_B: &str = "vg-credits-item-b";
const PLAIN_A: &str = "vg-credits-plain-a";
const PLAIN_B: &str = "vg-credits-plain-b";
const PLAIN_C: &str = "vg-credits-plain-c";
const SET_A: &str = "vg-credits-set-a";
const SET_B: &str = "vg-credits-set-b";
const SET_C: &str = "vg-credits-set-c";
const BRUTE: &str = "vg-credits-brute";
const WEAK: &str = "vg-credits-weak";
const SLAY: &str = "vg-credits-slay";
const GAIN: &str = "vg-credits-gain";
const GIGA: &str = "vg-credits-giga";
/// A unit token that trades with `BRUTE`.
const TOKEN: &str = "vg-credits-token";
/// S #105's shape: every destroyed card is exiled.
const EXILER: &str = "vg-credits-exiler";

const BONUS_PERCENT: i32 = 40;
const TURN_CREDITS: i32 = 10;
const KILL_CREDITS: i32 = 7;
const ITEM_PRICE_PERCENT: i32 = 75;
const GAIN_CREDITS: i32 = 5;
const GAIN_JADE: i32 = 2;
const SHAPE_SET: SetName = SetName::BossX;

/// The table the tests roll.
static TABLE: &[MarketLot] = &[MarketLot {
    pool: MarketPool::Ids(&[PLAIN_A, PLAIN_B, PLAIN_C]),
    count: 1,
}];

fn def(index: u32, id: &str, type_: &str, set: &str, tags: Value, stats: (i32, i32)) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": stats.0, "health": stats.1, "keywords": [], "text": id })
    } else {
        json!({ "keywords": [], "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (Credits fixture)"),
        "set": set,
        "type": type_,
        "tags": tags,
        "rarity": "Common",
        "token": false,
        "cost": 2,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn shape(both_players: bool) -> MarketShape {
    MarketShape {
        items: 1,
        item_price_percent: Some(ITEM_PRICE_PERCENT),
        sets: vec![SHAPE_SET],
        both_players: both_players.then_some(true),
    }
}

fn flagged(flags: StaticFlags) -> CardScripts {
    both(Script {
        static_flags: Some(flags),
        ..Script::default()
    })
}

fn watching() -> TriggerDef {
    TriggerDef::new(
        "vg-credits-giga",
        &[GameEventType::ResourceGained],
        |ctx, event| {
            if !gained_other_resource(event, ctx.controller) {
                return vec![];
            }
            vec![effects::set_cost_mod(json_as(json!({ "amount": -1 })))]
        },
    )
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    let field = |index, id| def(index, id, "Field Spell", "Core", json!([]), (0, 0));
    let spell = |index, id, set, tags| def(index, id, "Spell", set, tags, (0, 0));
    for card in [
        field(7769000, BONUS),
        field(7769001, TURN),
        field(7769002, TURN_OWN),
        field(7769003, KILL),
        field(7769004, SHOP),
        field(7769005, SHOP_OWN),
        spell(7769006, ITEM_A, "Core", json!(["Item"])),
        spell(7769007, ITEM_B, "Core", json!(["Item", "Crystal-Item"])),
        spell(7769008, PLAIN_A, "Core", json!([])),
        spell(7769009, PLAIN_B, "Core", json!([])),
        spell(7769010, PLAIN_C, "Core", json!([])),
        spell(7769011, SET_A, SHAPE_SET.as_str(), json!([])),
        spell(7769012, SET_B, SHAPE_SET.as_str(), json!([])),
        spell(7769013, SET_C, SHAPE_SET.as_str(), json!([])),
        def(7769014, BRUTE, "Unit", "Core", json!([]), (5, 5)),
        def(7769015, WEAK, "Unit", "Core", json!([]), (1, 1)),
        spell(7769016, SLAY, "Core", json!([])),
        spell(7769017, GAIN, "Core", json!([])),
        def(7769018, GIGA, "Unit", "Core", json!([]), (0, 20)),
        field(7769020, EXILER),
        CardDef {
            token: true,
            ..def(7769019, TOKEN, "Unit", "Core", json!([]), (5, 5))
        },
    ] {
        catalog.insert(card.id.clone(), card);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(
        BONUS.into(),
        flagged(StaticFlags {
            credit_bonus_percent: Some(BONUS_PERCENT),
            ..StaticFlags::default()
        }),
    );
    let triggered = |trigger: TriggerDef| {
        both(Script {
            triggers: vec![trigger],
            ..Script::default()
        })
    };
    scripts.insert(
        TURN.into(),
        triggered(credits_at_turn_start(
            TURN_CREDITS,
            "turnCredits",
            CreditsTo::EachPlayer,
        )),
    );
    scripts.insert(
        TURN_OWN.into(),
        triggered(credits_at_turn_start(
            TURN_CREDITS,
            "turnCredits",
            CreditsTo::Controller,
        )),
    );
    scripts.insert(
        KILL.into(),
        triggered(credits_per_kill(
            KILL_CREDITS,
            "killCredits",
            CreditsTo::EachPlayer,
        )),
    );
    scripts.insert(
        EXILER.into(),
        flagged(StaticFlags {
            destroyed_exiled: Some(true),
            ..StaticFlags::default()
        }),
    );
    scripts.insert(
        SHOP.into(),
        flagged(StaticFlags {
            market_shape: Some(shape(true)),
            ..StaticFlags::default()
        }),
    );
    scripts.insert(
        SHOP_OWN.into(),
        flagged(StaticFlags {
            market_shape: Some(shape(false)),
            ..StaticFlags::default()
        }),
    );
    scripts.insert(
        SLAY.into(),
        both(Script {
            cry: Some(hook(|ctx| {
                let enemy = opponent_of(ctx.controller);
                let first = ctx.state.players[enemy]
                    .units
                    .iter()
                    .flatten()
                    .filter_map(|pile| pile.first())
                    .map(|card| card.id.clone())
                    .next();
                first
                    .map(|id| {
                        effects::destroy(json_as(
                            json!({ "target": { "of": "instance", "instanceId": id } }),
                        ))
                    })
                    .into_iter()
                    .collect()
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        GAIN.into(),
        both(Script {
            cry: Some(hook(|_ctx| {
                vec![
                    gain_market_credits(GainMarketCreditsArgs {
                        amount: GAIN_CREDITS,
                        player: None,
                    }),
                    effects::add_jade(effects::AddJadeArgs {
                        amount: GAIN_JADE,
                        player: None,
                    }),
                ]
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        GIGA.into(),
        both(Script {
            hand_triggers: vec![watching()],
            ..Script::default()
        }),
    );
    register_scripts(scripts);
    register_marketplace_table(TABLE);
}

/// p1's main phase, units ready, `hand` in p1's hand.
fn board(seed: &str, p1_backrow: Value, p1_field: Value, p2_field: Value, hand: Value) -> Scenario {
    register();
    let atk = |list: Value| -> Value {
        Value::Array(
            list.as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|def| json!({ "def": def, "position": "ATK" }))
                .collect(),
        )
    };
    let mut s = scenario(json!({
        "seed": seed,
        "active": "p1",
        "p1": {
            "field": atk(p1_field), "backrow": p1_backrow, "hand": hand,
            "library": [WEAK, WEAK, WEAK, WEAK],
        },
        "p2": { "field": atk(p2_field), "hand": [], "library": [WEAK, WEAK, WEAK, WEAK] },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn credits(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].market_credits.unwrap_or(0)
}

fn gain(state: &mut GameState, player: PlayerId, amount: i32) -> Vec<GameEvent> {
    run_effect(
        state,
        gain_market_credits(GainMarketCreditsArgs { amount, player: None }),
        player,
    )
}

fn gains(events: &[GameEvent]) -> Vec<(PlayerId, GainedResource, i32)> {
    events
        .iter()
        .filter_map(|event| match event {
            GameEvent::ResourceGained {
                player,
                resource,
                amount,
            } => Some((*player, *resource, *amount)),
            _ => None,
        })
        .collect()
}

mod r7769000_a_credits_bonus_raises_each_gain_of_its_controllers {
    use super::*;

    #[test]
    fn r7769000_a_gain_is_raised_by_the_percent_rounded_down_on_its_controllers_side_only() {
        let mut s = board("r7769000", json!([BONUS]), json!([]), json!([]), json!([]));
        let state = s.state_mut();
        // 40% on 10 is 4; on 3, 1.
        let events = gain(state, P1, 10);
        assert_eq!(credits(state, P1), 14);
        assert_eq!(gains(&events), vec![(P1, GainedResource::Credits, 14)]);
        gain(state, P1, 3);
        assert_eq!(credits(state, P1), 18);
        gain(state, P2, 10);
        assert_eq!(credits(state, P2), 10);
    }

    #[test]
    fn r7769000_two_bonuses_add_and_a_spend_is_never_raised() {
        let mut s = board(
            "r7769000-two",
            json!([BONUS, BONUS]),
            json!([]),
            json!([]),
            json!([]),
        );
        let state = s.state_mut();
        gain(state, P1, 10);
        assert_eq!(credits(state, P1), 18);
    }
}

mod r7769001_credits_at_each_turn_start_while_the_aura_stands {
    use super::*;

    #[test]
    fn r7769001_each_player_gains_at_their_own_turn_start() {
        let mut s = board("r7769001", json!([TURN]), json!([]), json!([]), json!([]));
        s.end_turn();
        assert_eq!(credits(s.state(), P2), TURN_CREDITS);
        assert_eq!(credits(s.state(), P1), 0);
        s.end_turn();
        assert_eq!(credits(s.state(), P1), TURN_CREDITS);
        assert_eq!(credits(s.state(), P2), TURN_CREDITS);
    }

    #[test]
    fn r7769001_a_controller_only_aura_skips_the_other_players_turn() {
        let mut s = board("r7769001-own", json!([TURN_OWN]), json!([]), json!([]), json!([]));
        s.end_turn();
        assert_eq!(credits(s.state(), P2), 0);
        s.end_turn();
        assert_eq!(credits(s.state(), P1), TURN_CREDITS);
    }
}

mod r7769002_credits_for_each_unit_a_player_destroys {
    use super::*;

    #[test]
    fn r7769002_the_killers_controller_gains_on_either_side() {
        let mut s = board(
            "r7769002",
            json!([KILL]),
            json!([BRUTE]),
            json!([WEAK]),
            json!([]),
        );
        let brute = s.unit_at(P1, 1).id;
        let weak = s.unit_at(P2, 1).id;
        s.attack(brute.as_str(), weak.as_str());
        assert_eq!(credits(s.state(), P1), KILL_CREDITS);
        assert_eq!(credits(s.state(), P2), 0);
    }

    #[test]
    fn r7769002_a_destroy_names_no_killer_and_gives_no_one_credits() {
        let mut s = board(
            "r7769002-destroy",
            json!([KILL]),
            json!([]),
            json!([WEAK]),
            json!([SLAY]),
        );
        s.play(SLAY, json!({}));
        assert!(s.unit(P2, 1).is_none(), "the destroy landed");
        assert_eq!(credits(s.state(), P1), 0);
        assert_eq!(credits(s.state(), P2), 0);
    }
}

mod r8974001_a_killer_that_dies_with_its_victim {
    use super::*;

    fn death_of(s: &Scenario, id: &str) -> GameEvent {
        s.last_events()
            .iter()
            .find(|event| matches!(event, GameEvent::Destroyed { instance_id, .. } if instance_id == id))
            .cloned()
            .expect("it died")
    }

    fn named_on(event: &GameEvent) -> Option<PlayerId> {
        match event {
            GameEvent::Destroyed {
                killer_controller, ..
            } => *killer_controller,
            _ => None,
        }
    }

    #[test]
    fn r8974001_a_token_that_dies_killing_names_its_controller() {
        let mut s = board(
            "r8974001-token",
            json!([]),
            json!([TOKEN]),
            json!([BRUTE]),
            json!([]),
        );
        let (token, brute) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
        s.attack(token.as_str(), brute.as_str());
        let killed = death_of(&s, &brute);
        assert_eq!(named_on(&killed), Some(P1));
        assert_eq!(destroyer_of(s.state(), &killed), Some(P1));
        // Premise: the dead token is no longer anywhere to read.
        assert_eq!(destroyer_as_it_is_now(s.state(), &killed), None);
        // The token's own killer lies in its owner's graveyard, so its death needs no name.
        let token_died = death_of(&s, &token);
        assert_eq!(named_on(&token_died), None);
        assert_eq!(destroyer_of(s.state(), &token_died), Some(P2));
    }

    /// P1 steals one of P2's two Brutes and the other attacks it; the attacker's death.
    fn stolen_trade(p1_backrow: Value) -> (Scenario, GameEvent) {
        let mut s = board(
            "r8974001-stolen",
            p1_backrow,
            json!([]),
            json!([BRUTE, BRUTE]),
            json!([]),
        );
        let (stolen, other) = (s.unit_at(P2, 1).id, s.unit_at(P2, 2).id);
        run_effect(
            s.state_mut(),
            effects::steal(json_as(json!({ "instanceId": stolen }))),
            P1,
        );
        s.end_turn();
        s.attack(other.as_str(), stolen.as_str());
        assert!(s.unit(P1, 1).is_none(), "PREMISE: the stolen one died too");
        let killed = death_of(&s, &other);
        (s, killed)
    }

    #[test]
    fn r8974001_a_stolen_unit_exiled_as_it_dies_killing_names_its_thief() {
        let (s, killed) = stolen_trade(json!([EXILER]));
        assert_eq!(named_on(&killed), Some(P1));
        assert_eq!(destroyer_of(s.state(), &killed), Some(P1));
        // Premise: its owner's again in exile (R78).
        assert_eq!(destroyer_as_it_is_now(s.state(), &killed), Some(P2));
    }

    #[test]
    fn r8974001_r2618000_a_stolen_unit_in_its_thiefs_graveyard_needs_no_name() {
        let (s, killed) = stolen_trade(json!([]));
        assert_eq!(named_on(&killed), None);
        assert_eq!(destroyer_of(s.state(), &killed), Some(P1));
    }

    #[test]
    fn r8974001_an_ordinary_trade_and_a_destroy_carry_no_killer_controller() {
        let mut s = board(
            "r8974001-plain",
            json!([]),
            json!([BRUTE]),
            json!([BRUTE, TOKEN]),
            json!([SLAY]),
        );
        let (mine, theirs, token) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id, s.unit_at(P2, 2).id);
        s.attack(mine.as_str(), theirs.as_str());
        for (dead, killer) in [(&mine, P2), (&theirs, P1)] {
            let died = death_of(&s, dead);
            assert_eq!(named_on(&died), None);
            assert_eq!(destroyer_of(s.state(), &died), Some(killer));
        }
        s.play(SLAY, json!({}));
        let destroyed = death_of(&s, &token);
        assert_eq!(named_on(&destroyed), None);
        assert_eq!(destroyer_of(s.state(), &destroyed), None, "a destroy is no one's");
    }
}

mod r7769003_an_aura_shapes_the_marketplaces_offers {
    use super::*;

    fn rolled(s: &Scenario, seed: &str, player: PlayerId) -> Vec<MarketOffer> {
        let mut rng = Rng::new(seed, 0);
        roll_offers(s.state(), &mut rng, TABLE, player)
    }

    #[test]
    fn r7769003_an_item_comes_first_and_costs_its_percent() {
        let s = board("r7769003", json!([SHOP]), json!([]), json!([]), json!([]));
        let shaped = market_shape_for(s.state(), P1);
        assert_eq!(
            (shaped.items, shaped.item_price_percent, shaped.sets),
            (1, Some(ITEM_PRICE_PERCENT), vec![SHAPE_SET])
        );
        for n in 0..40 {
            let offers = rolled(&s, &format!("r7769003-{n}"), P1);
            assert_eq!(offers.len(), MARKETPLACE_OFFERS_PER_TURN as usize);
            let first = def_of(None, &offers[0].def_id);
            assert!(is_item(first), "the first offer is an Item: {}", first.id);
            for offer in &offers {
                let card = def_of(None, &offer.def_id);
                let quoted = tuned_price(
                    market_card_price(card, offer.radiant == Some(true)),
                    offer.buffs.unwrap_or(0),
                );
                let expected = if is_item(card) {
                    quoted * ITEM_PRICE_PERCENT / 100
                } else {
                    quoted
                };
                assert_eq!(offer.base, expected, "{}", card.id);
            }
        }
    }

    #[test]
    fn r7769003_the_shapes_set_comes_at_equal_odds_with_the_table() {
        let s = board("r7769003-odds", json!([SHOP]), json!([]), json!([]), json!([]));
        let rolls = 400;
        let from_set = (0..rolls)
            .filter(|n| {
                let offers = rolled(&s, &format!("r7769003-odds-{n}"), P1);
                def_of(None, &offers[1].def_id).set == SHAPE_SET
            })
            .count();
        // Equal odds: about half.
        assert!(
            (rolls * 2 / 5..=rolls * 3 / 5).contains(&from_set),
            "{from_set} of {rolls} second offers from the set"
        );
    }

    #[test]
    fn r7769003_a_controller_only_shape_leaves_the_other_players_offers_alone() {
        let s = board("r7769003-own", json!([SHOP_OWN]), json!([]), json!([]), json!([]));
        assert_eq!(market_shape_for(s.state(), P2), MarketShape::default());
        let bare = board("r7769003-own", json!([]), json!([]), json!([]), json!([]));
        for n in 0..10 {
            let seed = format!("r7769003-own-{n}");
            assert_eq!(rolled(&s, &seed, P2), rolled(&bare, &seed, P2));
        }
        let mine = rolled(&s, "r7769003-own-0", P1);
        assert!(is_item(def_of(None, &mine[0].def_id)));
    }

    #[test]
    fn r7769003_no_shape_rolls_as_before() {
        let s = board("r7769003-none", json!([]), json!([]), json!([]), json!([]));
        let offers = rolled(&s, "r7769003-none", P1);
        let ids: Vec<&str> = offers.iter().map(|offer| offer.def_id.as_str()).collect();
        assert_eq!(ids.len(), 3, "the three plain Spells and no more: {ids:?}");
        assert!(ids.iter().all(|id| [PLAIN_A, PLAIN_B, PLAIN_C].contains(id)));
    }

    #[test]
    fn r7769003_reroll_market_reshapes_an_open_marketplace_now_and_keeps_fixed_lots() {
        let mut s = board("r7769003-reroll", json!([SHOP]), json!([]), json!([]), json!([]));
        let state = s.state_mut();
        run_effect(
            state,
            effects::add_market_lot(json_as(json!({ "pool": [PLAIN_A], "price": 3 }))),
            P1,
        );
        let before: Vec<MarketOffer> = state.marketplace.as_ref().expect("open").offers.clone();
        run_effect(
            state,
            reroll_market(RerollMarketArgs {
                player: None,
                both_players: Some(true),
            }),
            P1,
        );
        let market = state.marketplace.as_ref().expect("open");
        assert_ne!(market.offers, before);
        assert!(market.offers.iter().any(|offer| offer.fixed == Some(true)));
        for player in [P1, P2] {
            let first = market
                .offers
                .iter()
                .find(|offer| offer.owner == Some(player) && offer.fixed.is_none())
                .expect("a rolled offer");
            assert!(is_item(def_of(None, &first.def_id)));
        }
    }
}

mod r7769004_a_set_joins_the_marketplace_for_good {
    use super::*;

    #[test]
    fn r7769004_both_players_roll_the_added_set_once_added() {
        let mut s = board("r7769004", json!([]), json!([]), json!([]), json!([]));
        let state = s.state_mut();
        for _ in 0..2 {
            run_effect(
                state,
                add_market_set(AddMarketSetArgs {
                    set: SHAPE_SET,
                    player: None,
                    both_players: Some(true),
                }),
                P1,
            );
        }
        assert_eq!(market_sets_of(state, P1), vec![SHAPE_SET]);
        assert_eq!(market_sets_of(state, P2), vec![SHAPE_SET]);
        assert!(state.marketplace.is_none(), "adding a set opens nothing");
        let seen: Vec<String> = (0..30)
            .flat_map(|n| {
                let mut rng = Rng::new(&format!("r7769004-{n}"), 0);
                roll_offers(state, &mut rng, TABLE, P2)
            })
            .map(|offer| offer.def_id)
            .collect();
        assert!(seen.iter().any(|id| def_of(None, id).set == SHAPE_SET));
        assert!(seen.iter().any(|id| def_of(None, id).set != SHAPE_SET));
    }
}

mod r7769005_a_gain_of_a_resource_other_than_mana_is_reported {
    use super::*;

    #[test]
    fn r7769005_credits_and_jade_gains_reach_a_hand_watcher_of_the_gainer() {
        let mut s = board("r7769005", json!([]), json!([]), json!([]), json!([GAIN, GIGA]));
        s.play(GAIN, json!({}));
        let reported = gains(s.last_events());
        assert_eq!(
            reported,
            vec![
                (P1, GainedResource::Credits, GAIN_CREDITS),
                (P1, GainedResource::Jade, GAIN_JADE),
            ]
        );
        let giga = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == GIGA)
            .expect("in hand");
        assert_eq!(giga.cost_mod, -2, "one step a gain");
    }

    #[test]
    fn r7769005_a_gain_of_nothing_and_a_spend_are_not_reported() {
        let mut s = board("r7769005-none", json!([]), json!([]), json!([]), json!([]));
        let state = s.state_mut();
        assert!(gains(&gain(state, P1, 0)).is_empty());
        gain(state, P1, 4);
        let mut events = Vec::new();
        let mut rng = Rng::new("r7769005-none", 0);
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        jackioh_engine::resources::spend_market_credits(&mut sink, P1, 2);
        assert!(gains(&events).is_empty());
    }

    #[test]
    fn r7769005_golden_texts_leave_the_marker_out() {
        let credits = GameEvent::MarketCreditsChanged { player: P1, value: 7 };
        let gained = GameEvent::ResourceGained {
            player: P1,
            resource: GainedResource::Credits,
            amount: 7,
        };
        assert_eq!(
            events_text(&[credits.clone(), gained.clone()]),
            events_text(std::slice::from_ref(&credits))
        );
        let s = board("r7769005-golden", json!([]), json!([]), json!([]), json!([]));
        let mut state = s.state().clone();
        let mut bare = state.clone();
        state.applied.push(AppliedAction {
            nonce: "golden".into(),
            events: vec![credits.clone(), gained],
            causes: Vec::new(),
        });
        bare.applied.push(AppliedAction {
            nonce: "golden".into(),
            events: vec![credits],
            causes: Vec::new(),
        });
        assert_eq!(view_texts(&state), view_texts(&bare));
    }

    #[test]
    fn r7769005_a_game_with_no_watcher_keeps_the_report_off_the_loop() {
        let watched = board("r7769005-watched", json!([]), json!([]), json!([]), json!([GIGA]));
        assert!(gains_watched(watched.state()));
        let mut s = board(
            "r7769005-unwatched",
            json!([]),
            json!([]),
            json!([]),
            json!([GAIN]),
        );
        assert!(!gains_watched(s.state()));
        s.play(GAIN, json!({}));
        assert_eq!(gains(s.last_events()).len(), 2, "still reported, as a marker");
        assert_eq!(credits(s.state(), P1), GAIN_CREDITS);
    }

    #[test]
    fn r9455000_a_fused_watcher_of_gains_is_heard() {
        // GIGA with a card fused in, and GIGA's text in another card: each runs the trigger.
        for (kept, food) in [(GIGA, WEAK), (WEAK, GIGA)] {
            let mut s = board(
                "r9455000-heard",
                json!([]),
                json!([]),
                json!([]),
                json!([GAIN, kept]),
            );
            let fused = s.fuse_in(kept, food);
            assert!(gains_watched(s.state()), "{kept}");
            s.play(GAIN, json!({}));
            assert_eq!(s.card(fused.id.as_str()).cost_mod, -2, "{kept}: one step a gain");
        }
    }

    #[test]
    fn r7769005_the_marker_takes_no_room_in_the_views_window() {
        let gain = GameEvent::ResourceGained {
            player: P1,
            resource: GainedResource::Jade,
            amount: 1,
        };
        let s = board("r7769005-window", json!([]), json!([]), json!([]), json!([]));
        let mut state = s.state().clone();
        state.applied.clear();
        let older: Vec<GameEvent> = (0..VIEW_EVENT_LIMIT)
            .flat_map(|turn| {
                [
                    gain.clone(),
                    GameEvent::TurnStarted {
                        player: P2,
                        turn: turn as i32,
                        extra: None,
                    },
                ]
            })
            .collect();
        let newest = vec![GameEvent::DrawOffered { player: P1 }, gain.clone()];
        let mut bare = state.clone();
        for (nonce, events) in [("older", older), ("newest", newest)] {
            bare.applied.push(AppliedAction {
                nonce: nonce.into(),
                events: events
                    .iter()
                    .filter(|event| !matches!(event, GameEvent::ResourceGained { .. }))
                    .cloned()
                    .collect(),
                causes: Vec::new(),
            });
            state.applied.push(AppliedAction {
                nonce: nonce.into(),
                events,
                causes: Vec::new(),
            });
        }
        for viewer in [P1, P2] {
            let all = view_for(&state, viewer).events;
            let without: Vec<GameEvent> = all
                .iter()
                .filter(|event| !matches!(event, GameEvent::ResourceGained { .. }))
                .cloned()
                .collect();
            assert_eq!(without, view_for(&bare, viewer).events);
            assert_eq!(all.last(), Some(&gain));
        }
        assert_eq!(view_texts(&state), view_texts(&bare));
    }
}
