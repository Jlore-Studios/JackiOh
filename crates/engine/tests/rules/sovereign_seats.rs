//! The Vainglorious Sovereigns' seat rules on `Handicap` (docs/vainglorious-sovereigns-set.md VS2, VS3, VS5;
//! R6063000–R6063006): a Boss Aura's mana curve, Coins and hand size, Prepare's turn-one mana, and the
//! Regenerating Deck.
//!
//! Fixtures: the vanilla `fx-1` up (`setup_catalog`), p1's deck `fx-1`…`fx-25`, p2's `fx-26`…`fx-50`, and a
//! stand-in for The Coin where a test deals it.

use jackioh_engine::effects::draw::{DrawArgs, DrawFromLibraryArgs, draw, draw_from_library};
use jackioh_engine::effects::give::{
    DrawFromOpponentArgs, TakeFromLibraryArgs, TakeFromLibraryPick, TakenRiders, draw_from_opponent,
    take_from_library,
};
use jackioh_engine::effects::library::{DiscardLibraryArgs, discard_library};
use jackioh_engine::effects::mana::{ChangeMaxManaArgs, RaiseManaCapArgs, change_max_mana, raise_mana_cap};
use jackioh_engine::effects::player_mods::{SetHandCapArgs, set_hand_cap};
use jackioh_engine::effects::swap::swap_library;
use jackioh_engine::effects::transform::{TransformTarget, vanilla};
use jackioh_engine::mana::{CrystalGain, move_mana_crystals, move_some_mana_crystals};
use jackioh_engine::regenerating::is_regenerating_copy;
use jackioh_engine::testkit::*;
use jackioh_engine::zones::{LibraryPosition, MoveToZoneOptions, OffFieldZone, move_to_zone};

use crate::rules::fixtures::catalog::vanilla_deck;
use crate::rules::fixtures::harness::{act, ids, in_hand, json_of, setup_catalog};

const P1: PlayerId = PlayerId::P1;
const P2: PlayerId = PlayerId::P2;

fn seats(p1: Option<Handicap>, p2: Option<Handicap>) -> PerPlayerOpt<Handicap> {
    PerPlayerOpt { p1, p2 }
}

fn curve(turns: &[i32]) -> Option<ManaCurve> {
    ManaCurve::new(turns)
}

fn decks() -> (Vec<String>, Vec<String>) {
    (vanilla_deck(DECK_SIZE, 1), vanilla_deck(DECK_SIZE, 1 + DECK_SIZE))
}

fn options(seed: &str, handicaps: PerPlayerOpt<Handicap>) -> CreateGameOptions {
    CreateGameOptions {
        seed: seed.to_string(),
        decks: decks(),
        handicaps: Some(handicaps),
        ..Default::default()
    }
}

fn created(seed: &str, handicaps: PerPlayerOpt<Handicap>) -> GameState {
    setup_catalog();
    create_game(&options(seed, handicaps))
}

fn input(player: PlayerId, body: ActionBody) -> ActionInput {
    ActionInput {
        body,
        player_id: player,
    }
}

/// Both mulligans answered, p1 keeping all and p2 returning `p2_returns` cards: turn 1, p1's main phase.
fn mulliganed(dealt: GameState, p2_returns: usize) -> GameState {
    let mut state = begin_game(&dealt).state;
    state.players.p1.auto_end_turn = Some(false);
    state.players.p2.auto_end_turn = Some(false);
    let keep = ids(&state.players.p1.hand);
    state = act(&state, input(P1, ActionBody::Mulligan { keep }));
    let keep = ids(state.players.p2.hand.iter().skip(p2_returns));
    act(&state, input(P2, ActionBody::Mulligan { keep }))
}

fn started(seed: &str, handicaps: PerPlayerOpt<Handicap>) -> GameState {
    mulliganed(created(seed, handicaps), 0)
}

fn pass_turn(state: &GameState) -> GameState {
    act(state, input(state.active, ActionBody::EndTurn))
}

/// endTurn until `seat` is active on its turn `turns`.
fn advance_to(state: GameState, seat: PlayerId, turns: i32) -> GameState {
    let mut next = state;
    for _ in 0..200 {
        if next.active == seat && next.players[seat].turns_started == turns {
            return next;
        }
        next = pass_turn(&next);
    }
    panic!("{seat} never reached turn {turns}");
}

/// Each seat's max mana at its turn starts, `turns` of each.
fn maxes_by_turn(seed: &str, handicaps: PerPlayerOpt<Handicap>, turns: usize) -> PerPlayer<Vec<i32>> {
    let mut state = started(seed, handicaps);
    let mut seen: PerPlayer<Vec<i32>> = PerPlayer::new(vec![state.players.p1.mana.max], vec![]);
    while seen.p1.len() < turns || seen.p2.len() < turns {
        state = pass_turn(&state);
        let active = state.active;
        seen[active].push(state.players[active].mana.max);
    }
    seen.p1.truncate(turns);
    seen.p2.truncate(turns);
    seen
}

/// `effects` as `controller`'s, through `apply_effects` (each followed by R6063005's settle); its events.
fn apply(state: &mut GameState, effects: Vec<Effect>, controller: PlayerId) -> Vec<GameEvent> {
    let mut events: Vec<GameEvent> = Vec::new();
    let mut rng = Rng::new(&state.seed, state.rng_cursor);
    {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        let mut ctx = make_context(
            &mut sink,
            None,
            HookOptions {
                controller: Some(controller),
                ..Default::default()
            },
        );
        apply_effects(&effects, &mut ctx);
    }
    state.rng_cursor = rng.cursor();
    events
}

/// A pile's cards as (definition, Radiant), sorted: what it holds, whichever copies.
fn faces(cards: &[CardInstance]) -> Vec<(String, bool)> {
    let mut faces: Vec<(String, bool)> = cards
        .iter()
        .map(|card| (card.def_id.clone(), card.radiant))
        .collect();
    faces.sort();
    faces
}

fn regenerating() -> Handicap {
    Handicap {
        regenerating_deck: Some(true),
        ..HUMAN_HANDICAP
    }
}

/// Stands in for The Coin: the engine deals the id and reads nothing else (as `rules/setup.rs`'s).
fn coin() -> CardDef {
    json_as(json!({
        "id": COIN_DEF_ID,
        "index": "T-coin",
        "name": "Fixture Coin",
        "set": "Core",
        "type": "Spell",
        "tags": ["Token"],
        "rarity": "Token",
        "token": true,
        "cost": 0,
        "base": { "keywords": [], "text": "gain 1 mana" },
        "radiant": { "keywords": [], "text": "gain 2 mana" },
    }))
}

fn coins_in(state: &GameState, player: PlayerId) -> usize {
    state.players[player]
        .hand
        .iter()
        .filter(|card| card.def_id == COIN_DEF_ID)
        .count()
}

mod mana_curve {
    use super::*;

    #[test]
    fn r6063000_a_mana_curve_is_the_seats_max_mana_turn_by_turn_holding_its_last_entry_its_bonus_and_cap_unread()
     {
        // The Weak Aura's curve on a seat whose bonus and cap would say otherwise; the Absolute Aura's.
        let weak = Handicap {
            mana_curve: curve(&[1, 1, 2]),
            mana_bonus: 3,
            mana_cap: 1,
            ..HUMAN_HANDICAP
        };
        let absolute = Handicap {
            mana_curve: curve(&[3, 5, 7, 9, 11]),
            ..HUMAN_HANDICAP
        };
        let maxes = maxes_by_turn("r6063000-curves", seats(Some(absolute), Some(weak)), 7);
        assert_eq!(maxes.p1, vec![3, 5, 7, 9, 11, 11, 11]);
        assert_eq!(maxes.p2, vec![1, 1, 2, 2, 2, 2, 2]);
        // The human's own refresh is unmoved beside it.
        let maxes = maxes_by_turn("r6063000-human", seats(None, Some(weak)), 5);
        assert_eq!(maxes.p1, vec![1, 2, 3, 4, 4]);
    }

    #[test]
    fn r6063000_what_stands_on_top_still_applies_and_the_mana_ceiling_still_caps_a_curve() {
        let normal = Handicap {
            mana_curve: curve(&[1, 2, 3, 4]),
            ..HUMAN_HANDICAP
        };
        let mut state = advance_to(started("r6063000-on-top", seats(None, Some(normal))), P2, 2);
        assert_eq!(state.players.p2.mana.max, 2);
        // A persistent modifier (S+ #95's) moves the maximum on top of the curve, now and at the next refresh.
        apply(
            &mut state,
            vec![change_max_mana(ChangeMaxManaArgs {
                amount: 2,
                player: None,
            })],
            P2,
        );
        assert_eq!(state.players.p2.mana.max, 4);
        let state = advance_to(state, P2, 3);
        assert_eq!(state.players.p2.mana.max, 5);

        // R5148000: an entry past MANA_CEILING holds MANA_CEILING.
        let towering = Handicap {
            mana_curve: curve(&[MANA_CEILING + 5]),
            ..HUMAN_HANDICAP
        };
        let state = started("r6063000-ceiling", seats(Some(towering), None));
        assert_eq!(state.players.p1.mana.max, MANA_CEILING);
        assert_eq!(state.players.p1.mana.current, MANA_CEILING);
    }

    #[test]
    fn r6063000_a_curve_is_one_to_mana_curve_max_turns_non_negative_entries_and_a_number_array_on_the_wire() {
        assert!(ManaCurve::new(&[0; MANA_CURVE_MAX_TURNS + 1]).is_none());
        let wire: Handicap = json_as(json!({
            "deckSize": DECK_SIZE, "manaBonus": 0, "manaCap": MAX_MANA, "extraOpeningCards": 0,
            "extraDrawsPerTurn": 0, "manaCurve": [2, 4, 6, 8],
        }));
        assert_eq!(
            wire.mana_curve.map(|c| c.turns().to_vec()),
            Some(vec![2, 4, 6, 8])
        );
        assert_eq!(json_of(wire)["manaCurve"], json!([2, 4, 6, 8]));
        let too_long: Result<Handicap, _> = serde_json::from_value(json!({
            "deckSize": DECK_SIZE, "manaBonus": 0, "manaCap": MAX_MANA, "extraOpeningCards": 0,
            "extraDrawsPerTurn": 0, "manaCurve": vec![1; MANA_CURVE_MAX_TURNS + 1],
        }));
        assert!(too_long.is_err_and(|error| error.to_string().contains("R6063000")));
        for bad in [curve(&[]), curve(&[1, -1])] {
            let handicap = Handicap {
                mana_curve: bad,
                ..HUMAN_HANDICAP
            };
            let refused = validate_handicap(&handicap, "p2").expect_err("refused");
            assert!(refused.message.contains("manaCurve"), "{}", refused.message);
        }
        // Absent, a game hashes as before: nothing new is stored.
        let plain = created("r6063000-absent", seats(None, None));
        assert!(json_of(&plain.players.p2)["handicap"].is_null());
    }

    #[test]
    fn r6063001_a_curve_seats_crystals_are_steps_of_its_curve_a_steal_takes_it_back_to_the_start() {
        let overpowering = Handicap {
            mana_curve: curve(&[2, 4, 6, 8]),
            ..HUMAN_HANDICAP
        };
        let mut state = advance_to(started("r6063001-steal", seats(None, Some(overpowering))), P2, 3);
        assert_eq!(state.players.p2.mana.max, 6);
        // S #7's steal: every crystal goes, the thief holds the mana they gave past its cap (R4331001).
        let (lost, gained) = move_mana_crystals(&mut state, P1, P2, CrystalGain::PastTheCap);
        assert_eq!((lost, gained), (6, 6));
        assert_eq!(state.players.p2.mana.max, 0);
        // Its next turn is its curve's first step again.
        let state = advance_to(state, P2, 4);
        assert_eq!(state.players.p2.mana.max, 2);
        let state = advance_to(state, P2, 5);
        assert_eq!(state.players.p2.mana.max, 4);
    }

    #[test]
    fn r6063001_a_held_curve_loses_a_step_to_one_stolen_crystal_and_a_cap_raise_climbs_past_its_end() {
        let normal = Handicap {
            mana_curve: curve(&[1, 2, 3, 4]),
            ..HUMAN_HANDICAP
        };
        let mut state = advance_to(started("r6063001-some", seats(None, Some(normal))), P2, 6);
        assert_eq!(state.players.p2.mana.max, 4);
        // IA #135: one crystal off the held curve is one step down it.
        let (lost, gained) = move_some_mana_crystals(&mut state, P1, P2, 1);
        assert_eq!((lost, gained), (1, 1));
        assert_eq!(state.players.p2.mana.max, 3);

        let mut state = advance_to(started("r6063001-raise", seats(None, Some(normal))), P2, 6);
        // FvH #18: the cap rises by 2 crystals, so a seat six turns in stands two past its curve's end.
        apply(
            &mut state,
            vec![raise_mana_cap(RaiseManaCapArgs {
                amount: 2,
                player: None,
            })],
            P2,
        );
        assert_eq!(state.players.p2.mana.max, 6);
        assert_eq!(mana::mana_cap_of(&state.players.p2), 6);
    }
}

mod coins_and_hand {
    use super::*;

    fn with_coin() {
        setup_catalog();
        let mut catalog = registered_catalog().clone();
        catalog.insert(coin().id, coin());
        register_catalog(catalog);
    }

    #[test]
    fn r6063002_the_weak_auras_seat_is_dealt_no_coin_and_a_count_replaces_its_seats_entry() {
        with_coin();
        let weak = Handicap {
            opening_coins: Some(0),
            mana_curve: curve(&[1, 1, 2]),
            ..HUMAN_HANDICAP
        };
        let twice = Handicap {
            opening_coins: Some(2),
            ..HUMAN_HANDICAP
        };
        let state = mulliganed(
            create_game(&options("r6063002", seats(Some(twice), Some(weak)))),
            0,
        );
        assert_eq!(coins_in(&state, P2), 0);
        assert_eq!(coins_in(&state, P1), 2);
        assert_eq!(opening_coins_of(&state, P2), 0);
        // Absent, the seat's OPENING_COINS entry.
        with_coin();
        let state = mulliganed(
            create_game(&options("r6063002-plain", seats(Some(twice), None))),
            0,
        );
        assert_eq!(coins_in(&state, P2) as i32, OPENING_COINS[1]);
        setup_catalog();
    }

    #[test]
    fn r6063003_a_hand_cap_of_12_burns_the_13th_card_and_shows_as_a_set_hand_size() {
        let overpowering = Handicap {
            hand_cap: Some(12),
            ..HUMAN_HANDICAP
        };
        let mut state = started("r6063003", seats(Some(overpowering), None));
        assert_eq!(hand_cap_of(&state, P1), 12);
        let held = state.players.p1.hand.len() as i32;
        in_hand(&mut state, "fx-50", P1, 11 - held);
        let events = apply(
            &mut state,
            vec![draw(DrawArgs {
                count: 2,
                player: None,
            })],
            P1,
        );
        assert_eq!(state.players.p1.hand.len(), 12);
        let burned = collect_events!(&events, GameEvent::Burned { owner, .. } if *owner == P1 => ());
        assert_eq!(burned.len(), 1, "the 13th burns");
        // Public, as a set hand size is (R1143).
        assert_eq!(view_for(&state, P2).opponent.hand_cap, Some(12));
        assert_eq!(view_for(&state, P2).you.hand_cap, None);
    }

    #[test]
    fn r6063003_a_size_a_card_sets_later_wins_and_the_handicaps_is_held_to_hand_cap_max() {
        let big = Handicap {
            hand_cap: Some(12),
            ..HUMAN_HANDICAP
        };
        let mut state = started("r6063003-set", seats(Some(big), None));
        // Meditative #79's "your hand size is N", latest wins.
        apply(
            &mut state,
            vec![set_hand_cap(SetHandCapArgs {
                cap: HAND_CAP,
                player: None,
            })],
            P1,
        );
        assert_eq!(hand_cap_of(&state, P1), HAND_CAP);
        let huge = Handicap {
            hand_cap: Some(HAND_CAP_MAX + 6),
            ..HUMAN_HANDICAP
        };
        let state = started("r6063003-max", seats(Some(huge), None));
        assert_eq!(hand_cap_of(&state, P1), HAND_CAP_MAX);
        // HAND_CAP itself stores nothing.
        let same = Handicap {
            hand_cap: Some(HAND_CAP),
            ..HUMAN_HANDICAP
        };
        let state = created("r6063003-same", seats(Some(same), None));
        assert!(state.players.p1.handicap.is_none());
    }

    #[test]
    fn r6063004_turn_one_mana_raises_the_seats_first_turn_only_on_a_refresh_or_a_curve() {
        let prepared = Handicap {
            turn_one_mana: Some(2),
            ..HUMAN_HANDICAP
        };
        let strong = Handicap {
            mana_curve: curve(&[2, 3, 4, 5]),
            turn_one_mana: Some(3),
            ..HUMAN_HANDICAP
        };
        let maxes = maxes_by_turn("r6063004", seats(Some(prepared), Some(strong)), 3);
        assert_eq!(maxes.p1, vec![3, 2, 3]);
        assert_eq!(maxes.p2, vec![5, 3, 4]);
        // Its first turn refreshes current to it too.
        let state = started("r6063004-current", seats(Some(prepared), None));
        assert_eq!(state.players.p1.mana.current, 3);
    }
}

mod regenerating_deck {
    use super::*;

    #[test]
    fn r6063005_the_library_keeps_its_starting_cards_through_the_opening_hand_and_every_draw_and_never_fatigues()
     {
        let state = started("r6063005-holds", seats(None, Some(regenerating())));
        let dealt = faces(state.players.p2.regenerating.as_deref().expect("armed"));
        assert_eq!(dealt.len() as i32, DECK_SIZE);
        assert_eq!(state.players.p2.library.len() as i32, DECK_SIZE);
        assert_eq!(faces(&state.players.p2.library), dealt);
        // Past more draws than the deck holds: the count holds and no draw fatigues.
        let mut state = state;
        for turn in 1..=(DECK_SIZE + 2) {
            state = advance_to(state, P2, turn);
            assert_eq!(state.players.p2.library.len() as i32, DECK_SIZE, "turn {turn}");
            assert_eq!(faces(&state.players.p2.library), dealt, "turn {turn}");
            assert_eq!(state.players.p2.fatigue_count, 0);
        }
        // The other seat's library runs out as ever.
        assert!(state.players.p1.library.len() < DECK_SIZE as usize);
    }

    #[test]
    fn r6063005_a_mill_or_a_named_draw_regenerates_each_card_a_fresh_copy_under_a_new_number() {
        let mut state = started("r6063005-mill", seats(None, Some(regenerating())));
        let dealt = faces(&state.players.p2.library);
        let top: Vec<String> = ids(state.players.p2.library.iter().take(3));
        apply(
            &mut state,
            vec![discard_library(DiscardLibraryArgs {
                player: None,
                instance_ids: Some(top.clone()),
            })],
            P2,
        );
        assert_eq!(state.players.p2.graveyard.len(), 3);
        assert_eq!(state.players.p2.library.len() as i32, DECK_SIZE);
        assert_eq!(faces(&state.players.p2.library), dealt);
        assert!(
            top.iter()
                .all(|id| !state.players.p2.library.iter().any(|card| &card.id == id))
        );
        // A tutor's named draw too.
        let wanted = state.players.p2.library[5].def_id.clone();
        let hand = state.players.p2.hand.len();
        apply(
            &mut state,
            vec![draw_from_library(DrawFromLibraryArgs {
                def_id: Some(wanted.clone()),
                ..Default::default()
            })],
            P2,
        );
        assert_eq!(state.players.p2.hand.len(), hand + 1);
        assert_eq!(faces(&state.players.p2.library), dealt);
        assert!(state.players.p2.library.iter().any(|card| card.def_id == wanted));
    }

    #[test]
    fn r6063005_a_fresh_copy_is_the_card_as_its_deck_marks_dealt_it() {
        let marks = PerPlayerOpt {
            p1: None,
            p2: Some(vec![DeckMark {
                index: 0,
                radiant: true,
                upgrades: 0,
            }]),
        };
        setup_catalog();
        let created = create_game(&CreateGameOptions {
            deck_marks: Some(marks),
            ..options("r6063005-marks", seats(None, Some(regenerating())))
        });
        let mut state = mulliganed(created, 0);
        let marked = (format!("fx-{}", 1 + DECK_SIZE), true);
        let in_library = |state: &GameState| {
            state
                .players
                .p2
                .library
                .iter()
                .find(|card| card.radiant)
                .map(|card| card.id.clone())
        };
        // Wherever the marked card went in the deal, a Radiant copy stands in the library.
        let first = in_library(&state).expect("a Radiant copy in the library");
        apply(
            &mut state,
            vec![discard_library(DiscardLibraryArgs {
                player: None,
                instance_ids: Some(vec![first.clone()]),
            })],
            P2,
        );
        let again = in_library(&state).expect("a fresh Radiant copy");
        assert_ne!(again, first);
        assert!(faces(&state.players.p2.library).contains(&marked));
    }

    #[test]
    fn r6063005_a_card_shuffled_in_later_is_added_as_any_card_and_not_regenerated() {
        let mut state = started("r6063005-added", seats(None, Some(regenerating())));
        let mut stranger = in_hand(&mut state, "fx-1", P2, 1).remove(0);
        move_to_zone(
            &mut state,
            &mut stranger,
            OffFieldZone::Library,
            MoveToZoneOptions {
                position: Some(LibraryPosition::Top),
                ..Default::default()
            },
        );
        assert_eq!(state.players.p2.library.len() as i32, DECK_SIZE + 1);
        assert!(!is_regenerating_copy(&state, &stranger.id));
        apply(
            &mut state,
            vec![discard_library(DiscardLibraryArgs {
                player: None,
                instance_ids: Some(vec![stranger.id.clone()]),
            })],
            P2,
        );
        assert_eq!(state.players.p2.library.len() as i32, DECK_SIZE);
        assert!(!state.players.p2.library.iter().any(|card| card.def_id == "fx-1"));
        // A mulligan's returned cards go back beside the copies that replaced them, as such cards.
        let state = mulliganed(created("r6063005-mulligan", seats(None, Some(regenerating()))), 2);
        assert_eq!(state.players.p2.library.len() as i32, DECK_SIZE + 2);
    }

    #[test]
    fn r6063005_a_game_with_a_regenerating_seat_folds_to_the_same_hash() {
        let handicaps = seats(
            None,
            Some(Handicap {
                mana_curve: curve(&[1, 1, 2]),
                opening_coins: Some(0),
                hand_cap: Some(12),
                regenerating_deck: Some(true),
                ..HUMAN_HANDICAP
            }),
        );
        let seed = "r6063005-fold";
        let mut state = begin_game(&created(seed, handicaps.clone())).state;
        let mut policy = Rng::new(&format!("{seed}-policy"), 0);
        let mut log: Vec<Action> = Vec::new();
        while state.result.is_none() {
            assert!(log.len() <= 5000, "{seed} did not finish");
            let player = seat_to_act(&state).expect("a seat to act");
            let chosen =
                subsystems::ai_policy::choose_action(&state, player, &mut policy).expect("an action");
            let action = Action::new(chosen, player, format!("sv{}", log.len()));
            let result = reduce(&state, &action);
            assert!(result.error.is_none(), "{:?}", result.error);
            log.push(action);
            state = result.state;
            assert!(state.players.p2.fatigue_count == 0);
        }
        setup_catalog();
        let replayed = fold(&FoldArgs {
            seed: seed.to_string(),
            decks: decks(),
            log,
            handicaps: Some(handicaps),
            ..Default::default()
        });
        assert!(replayed.errors.is_empty(), "{:?}", replayed.errors);
        assert_eq!(hash_state(&replayed.state), hash_state(&state));
        assert_eq!(replayed.state.result, state.result);
    }

    #[test]
    fn r6063006_a_change_aimed_at_a_starting_cards_copy_in_the_library_does_nothing_to_it() {
        let mut state = started("r6063006-change", seats(None, Some(regenerating())));
        let target = state.players.p2.library[0].clone();
        assert!(is_regenerating_copy(&state, &target.id));
        // A verb that honours Immutable skips it, with no event.
        let events = apply(
            &mut state,
            vec![vanilla(TransformTarget {
                instance_id: Some(target.id.clone()),
                target: None,
            })],
            P1,
        );
        assert!(events.is_empty());
        // Any other change, a mark, a cost change or a transform written on it, is undone.
        let id = target.id.clone();
        let rewrite = Effect::new("test:rewrite", move |ctx| {
            if let Some(card) = find_instance_mut(ctx.state, &id) {
                card.radiant = true;
                card.cost_mod -= 2;
                card.def_id = "fx-1".to_string();
                card.vanilla = true;
            }
        });
        apply(&mut state, vec![rewrite], P1);
        let after = state.players.p2.library[0].clone();
        assert_eq!(after.id, target.id);
        assert_eq!(after.def_id, target.def_id);
        assert!(!after.radiant && after.cost_mod == 0 && !after.vanilla);
        // A card shuffled in later is an ordinary card: the same verb changes it.
        let mut stranger = in_hand(&mut state, "fx-3", P2, 1).remove(0);
        move_to_zone(
            &mut state,
            &mut stranger,
            OffFieldZone::Library,
            MoveToZoneOptions {
                position: Some(LibraryPosition::Top),
                ..Default::default()
            },
        );
        let events = apply(
            &mut state,
            vec![vanilla(TransformTarget {
                instance_id: Some(stranger.id.clone()),
                target: None,
            })],
            P1,
        );
        assert_eq!(events.len(), 1, "{events:?}");
        let changed = state
            .players
            .p2
            .library
            .iter()
            .find(|card| card.id == stranger.id);
        assert!(changed.is_some_and(|card| card.vanilla));
    }

    #[test]
    fn r6063006_no_steal_or_library_swap_takes_a_starting_cards_copy_for_another_player() {
        let mut state = started("r6063006-steal", seats(None, Some(regenerating())));
        let library = ids(&state.players.p2.library);
        let hand = ids(&state.players.p1.hand);
        let events = apply(
            &mut state,
            vec![
                draw_from_opponent(DrawFromOpponentArgs { end: None }),
                take_from_library(TakeFromLibraryArgs {
                    pick: Some(TakeFromLibraryPick::Top),
                    count: Some(2),
                    riders: TakenRiders {
                        radiant: Some(true),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
                swap_library(),
            ],
            P1,
        );
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, GameEvent::Stolen { .. } | GameEvent::Swapped { .. })),
            "{events:?}"
        );
        assert_eq!(ids(&state.players.p2.library), library);
        assert_eq!(ids(&state.players.p1.hand), hand);
        assert!(state.players.p2.library.iter().all(|card| !card.radiant));
        // A card shuffled in later is an ordinary card: it can be stolen.
        let mut stranger = in_hand(&mut state, "fx-2", P2, 1).remove(0);
        move_to_zone(
            &mut state,
            &mut stranger,
            OffFieldZone::Library,
            MoveToZoneOptions {
                position: Some(LibraryPosition::Bottom),
                ..Default::default()
            },
        );
        apply(
            &mut state,
            vec![draw_from_opponent(DrawFromOpponentArgs { end: None })],
            P1,
        );
        assert!(state.players.p1.hand.iter().any(|card| card.id == stranger.id));
        assert_eq!(state.players.p2.library.len() as i32, DECK_SIZE);
    }
}
