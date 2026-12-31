//! The real engine through `actor::engine` (BUILD §4, §9.4, §8, SURFACE §11.3).

use std::panic::{AssertUnwindSafe, catch_unwind};

use jackioh_engine::{Action, ActionBody, CardDef, CreateGameArgs, FoldArgs, GameState, Phase, PlayerId};
use jackioh_server::actor::engine::{
    Pinned, begin_game, create_game, deal_random_deck, hash_state, legal_actions, reduce, snapshot,
    summarize_with_swing_turns, view_for,
};
use serde_json::{Value, json};

/// Actions that would end the game or that only the server may send (R79, R84). The walk avoids
/// them as SPEC §10.7's policy does: it looks for the first card play, not a way out of the match.
const NEVER_CHOOSE: &[&str] =
    &["concede", "offerDraw", "answerDraw", "timeout", "disconnectExpired", "ceilingReached"];

fn deckable_pool() -> Vec<String> {
    jackioh_cards::register_all();
    jackioh_cards::CATALOG.iter().filter(|(_, def)| !def.is_token()).map(|(id, _)| id.clone()).collect()
}

fn args(seed: &str, decks: &(Vec<String>, Vec<String>)) -> CreateGameArgs {
    CreateGameArgs { seed: seed.to_string(), decks: decks.clone(), ..CreateGameArgs::default() }
}

/// What a caught panic said (`create_game` panics with the refusal text, SURFACE §4.4.9).
fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        return (*text).to_string();
    }
    if let Some(text) = payload.downcast_ref::<String>() {
        return text.clone();
    }
    "a panic without a message".to_string()
}

/// Two legal, disjoint decks; slices grow until `createGame` accepts (BUILD §2).
fn decks_the_engine_accepts(pool: &[String], seed: &str) -> (GameState, (Vec<String>, Vec<String>)) {
    let mut refusals: Vec<String> = Vec::new();
    let mut size = 1;
    while size * 2 <= pool.len() {
        let decks = (pool[..size].to_vec(), pool[size..size * 2].to_vec());
        let game = args(seed, &decks);
        match catch_unwind(AssertUnwindSafe(|| create_game(Pinned::default(), &game))) {
            Ok(state) => return (state, decks),
            Err(payload) => {
                let refusal = panic_text(payload.as_ref());
                if !refusals.contains(&refusal) {
                    refusals.push(refusal);
                }
            }
        }
        size += 1;
    }
    panic!("the real engine refused every deck size built from the catalog:\n  {}", refusals.join("\n  "));
}

/// The instance ids of a seat's hand, read through its own view (§10.8).
fn hand_ids(state: &GameState, player: PlayerId) -> Vec<String> {
    let view =
        serde_json::to_value(view_for(Pinned::default(), state, player)).expect("PlayerView serializes");
    view["you"]["hand"]
        .as_array()
        .map(|cards| {
            cards.iter().filter_map(|card| card["instanceId"].as_str().map(str::to_string)).collect()
        })
        .unwrap_or_default()
}

mod the_real_engine_port_src_match_engine_real_ts {
    use super::*;

    #[test]
    fn builds_without_the_engine_reporting_a_missing_export() {
        let _create = create_game;
        let _reduce = reduce;
        let _snapshot = snapshot;
        jackioh_cards::register_all();
        assert!(!jackioh_engine::registered_catalog().is_empty());
    }

    #[test]
    fn registers_the_card_catalog_so_create_game_accepts_a_deck_of_real_card_ids() {
        let pool = deckable_pool();

        let (state, decks) = decks_the_engine_accepts(&pool, "engine-real-createGame");

        assert_eq!(decks.0[0], pool[0]);
        assert_eq!(snapshot(&state).phase, Phase::Setup);
        assert_eq!(snapshot(&state).result, None);
        assert_eq!(snapshot(&state).mulligan_owed, Vec::<PlayerId>::new());
        let begun = begin_game(Pinned::default(), &state).state;
        let opened = snapshot(&begun);
        assert_eq!(opened.phase, Phase::Mulligan);
        assert_eq!(opened.turn, 0);
        assert_eq!(opened.pending_for, None);
        assert_eq!(opened.mulligan_owed, vec![PlayerId::P1, PlayerId::P2]);
    }

    #[test]
    fn reduces_a_first_real_card_play_without_throwing() {
        let pool = deckable_pool();

        let (created, _decks) = decks_the_engine_accepts(&pool, "engine-real-firstplay");
        let mut state = begin_game(Pinned::default(), &created).state;

        // Walk the real game through the port's surface (`snapshot`, `legalActions`, `reduce`) until
        // a card is played.
        let mut played: Option<ActionBody> = None;
        let mut steps = 0;
        while played.is_none() && steps < 400 && snapshot(&state).result.is_none() {
            let at = snapshot(&state);
            // With a prompt open only its holder may act (§9.3); while both mulligans are open
            // (R265), the first seat still owing one; otherwise the active player.
            let player = at.pending_for.or_else(|| at.mulligan_owed.first().copied()).unwrap_or(at.active);
            let options: Vec<ActionBody> = legal_actions(Pinned::default(), &state, player)
                .into_iter()
                .filter(|body| !NEVER_CHOOSE.contains(&body.action_type().as_str()))
                .collect();
            let choice = options
                .iter()
                .find(|body| matches!(body, ActionBody::Play { .. }))
                .or_else(|| options.iter().find(|body| !matches!(body, ActionBody::EndTurn)))
                .or_else(|| options.first())
                .cloned();
            let Some(choice) = choice else { break };

            let action = Action::new(choice.clone(), player, format!("step-{steps}"));
            let result = reduce(Pinned::default(), &state, &action);

            assert_eq!(result.error, None, "{} was offered but refused", choice.action_type().as_str());
            state = result.state;
            if matches!(choice, ActionBody::Play { .. }) {
                played = Some(choice);
            }
            steps += 1;
        }

        assert!(played.is_some(), "no card was played in {steps} actions");
        assert!(snapshot(&state).turn > 0);
        assert!(!hash_state(&state).is_empty());
        let view = serde_json::to_value(view_for(Pinned::default(), &state, PlayerId::P1))
            .expect("PlayerView serializes");
        assert!(!view.is_null());
    }
}

/// R258's deal, through the real port: `buildAiDeck` over the registered catalog, nothing banned.
/// The deck size is whatever the real engine accepts, and the pair must be a game `createGame` takes.
mod all_randoms_deal_r258_src_match_engine_real_ts {
    use super::*;

    #[test]
    fn r258_deals_twenty_distinct_deckable_cards_the_real_engine_accepts_the_same_for_the_same_seed() {
        let pool = deckable_pool();
        let size = decks_the_engine_accepts(&pool, "r258-size").1.0.len();

        let p1 = deal_random_deck("r258-match:p1-deck", None);
        let p2 = deal_random_deck("r258-match:p2-deck", None);

        for deck in [&p1, &p2] {
            assert_eq!(deck.len(), size);
            let mut distinct = deck.clone();
            distinct.sort();
            distinct.dedup();
            assert_eq!(distinct.len(), deck.len());
            for card_id in deck {
                let def = jackioh_cards::CATALOG.get(card_id);
                assert!(def.is_some(), "{card_id}");
                assert!(!def.is_some_and(CardDef::is_token), "{card_id}");
            }
        }
        let state = create_game(Pinned::default(), &args("r258-match", &(p1.clone(), p2.clone())));
        assert_eq!(snapshot(&state).phase, Phase::Setup);

        assert_eq!(deal_random_deck("r258-match:p1-deck", None), p1);
        assert_eq!(deal_random_deck("r258-match:p1-deck", None), p1);
        assert_ne!(p2, p1);
    }

    /// R9288000: every deal of the port, a format's and a stronger bot's included, is a player's, primed.
    #[test]
    fn r9288000_every_random_deck_the_server_deals_is_primed() {
        use jackioh_ai::{AiDeckOptions, build_ai_deck};
        use jackioh_engine::{DECK_SIZE, Format, Rng};
        let seed = "r9288000:p1-deck";
        let deal = |options: AiDeckOptions| build_ai_deck(&mut Rng::new(seed, 0), DECK_SIZE, &options);
        assert_eq!(deal_random_deck(seed, None), deal(AiDeckOptions::player()));
        assert_eq!(
            jackioh_server::actor::engine::deal_random_deck_in(seed, None, Some(Format::Classic)),
            deal(AiDeckOptions { format: Some(Format::Classic), ..AiDeckOptions::player() })
        );
    }
}

/// R376's record, through the real port: a real match played to a concede and summarized off its
/// log, proving the adapter hands over the engine's answer.
mod a_finished_matchs_record_r376_src_match_engine_real_ts {
    use super::*;

    fn fold_args(seed: &str, decks: &(Vec<String>, Vec<String>), log: &[Action]) -> FoldArgs {
        serde_json::from_value(json!({ "seed": seed, "decks": [decks.0, decks.1], "log": log }))
            .expect("FoldArgs from TS's literal")
    }

    fn act(state: &mut GameState, log: &mut Vec<Action>, player: PlayerId, body: ActionBody) {
        let action = Action::new(body, player, format!("r376-{}", log.len()));
        let result = reduce(Pinned::default(), state, &action);
        assert_eq!(result.error, None, "{} refused", action.body.action_type().as_str());
        log.push(action);
        *state = result.state;
    }

    #[test]
    fn r376_summarizes_a_real_match_off_its_log_and_makes_nothing_of_an_unfinished_one() {
        let pool = deckable_pool();
        let (created, decks) = decks_the_engine_accepts(&pool, "r376-real");
        let mut state = begin_game(Pinned::default(), &created).state;

        let mut log: Vec<Action> = Vec::new();
        let keep = hand_ids(&state, PlayerId::P1);
        act(&mut state, &mut log, PlayerId::P1, ActionBody::Mulligan { keep });
        let keep = hand_ids(&state, PlayerId::P2);
        act(&mut state, &mut log, PlayerId::P2, ActionBody::Mulligan { keep });
        assert!(
            summarize_with_swing_turns(Pinned::default(), &fold_args("r376-real", &decks, &log)).is_none()
        );
        act(&mut state, &mut log, PlayerId::P1, ActionBody::EndTurn);
        act(&mut state, &mut log, PlayerId::P2, ActionBody::Concede);

        let summary = summarize_with_swing_turns(Pinned::default(), &fold_args("r376-real", &decks, &log))
            .expect("a finished game's summary");
        let summary: Value = serde_json::to_value(&summary).expect("GameSummary serializes");
        assert_eq!(summary["first"], json!("p1"));
        assert_eq!(summary["winner"], json!("p1"));
        assert_eq!(summary["reason"], json!("concede"));
        assert_eq!(summary["turns"], json!(2));
        assert_eq!(summary["seats"]["p1"]["deck"], json!(decks.0));
        assert_eq!(summary["seats"]["p1"]["opening"].as_array().map(Vec::len), Some(3));
        // §2.1, R244: the seat going second opens with its four cards and The Coin, which is Created,
        // so it is no opening-hand card but that seat's Created card, never used (R2089000).
        assert_eq!(summary["seats"]["p2"]["opening"].as_array().map(Vec::len), Some(4));
        assert_eq!(summary["seats"]["p2"]["createdUnused"], json!([jackioh_engine::COIN_DEF_ID]));
        assert_eq!(summary["seats"]["p2"]["drawn"].as_array().map(Vec::len), Some(1));
    }
}

/// R6370000, R6369000: a format game through the real port, as the server deals and folds it.
mod r6370000_a_format_game {
    use super::*;
    use std::collections::BTreeSet;

    use jackioh_engine::effects::better_in_every_way;
    use jackioh_engine::{Format, GameEvent, ReduceResult, Rng};
    use jackioh_server::actor::engine::{create_game_args, deal_random_deck_in, fold};
    use jackioh_server::actor::registry::stored_fold_args;
    use jackioh_server::db::store::{MatchRow, QueueMode};

    /// Every non-token card the game made (`created`), by def id; no fused or crafted one (R179, R882).
    fn generated(state: &GameState) -> Vec<(String, jackioh_engine::SetName)> {
        let mut made = Vec::new();
        for seat in [PlayerId::P1, PlayerId::P2] {
            let side = &state.players[seat];
            let field = side
                .units
                .iter()
                .flatten()
                .flatten()
                .chain(side.backrow.iter().flatten())
                .chain(side.carried.iter().flatten().flatten());
            let cards = side
                .library
                .iter()
                .chain(&side.hand)
                .chain(&side.graveyard)
                .chain(&side.exile)
                .chain(&side.resolving)
                .chain(field);
            for card in cards.filter(|card| card.created.is_some()) {
                let def = pinned_def(state, &card.def_id);
                if !def.is_token() && def.ingredients.is_none() && def.craft.is_none() {
                    made.push((card.def_id.clone(), def.set));
                }
            }
        }
        made
    }

    /// Every card the format's text names (R279), transitively, which R6369000 leaves alone.
    fn named_in(format: Format) -> BTreeSet<String> {
        let mut named = BTreeSet::new();
        let mut open: Vec<&CardDef> =
            jackioh_cards::CATALOG.values().filter(|def| format.holds(def.set)).collect();
        while let Some(def) = open.pop() {
            for id in def.refs.iter().flatten() {
                if named.insert(id.clone())
                    && let Some(next) = jackioh_cards::CATALOG.get(id)
                {
                    open.push(next);
                }
            }
        }
        named
    }

    fn pinned_def<'a>(state: &'a GameState, def_id: &str) -> &'a CardDef {
        Pinned::default().run(|| jackioh_engine::catalog::def_of(Some(state), def_id))
    }

    /// What the walk never casts, as it lawfully generates outside the format (R6369000): KY's Trial (#82)
    /// a card of the set its player Discovers (R831004), and Transmogulate (#83) more distinct Legendaries
    /// than the format holds (R35), topped up from the whole pool (#7441), as Conjure KY (#57) and Bob's Plan
    /// (M+ #1) top up (R3563000).
    const GENERATES_OUTSIDE: [&str; 4] = ["core-057", "core-082", "core-083", "meditativeplus-001"];

    fn generates_outside_its_format(state: &GameState, player: PlayerId, body: &ActionBody) -> bool {
        let ActionBody::Play { instance_id, .. } = body else {
            return false;
        };
        state.players[player]
            .hand
            .iter()
            .any(|card| card.id == *instance_id && GENERATES_OUTSIDE.contains(&card.def_id.as_str()))
    }

    /// Whether `to` is better in every way than `from` (R7768002: VG #112 Level Juice, #137 Small Shopper) and
    /// the format holds no Unit that is, so the draw fell back to every set (R6369000).
    fn better_only_outside(format: Format, from: &str, to: &str) -> bool {
        let Some(old) = jackioh_cards::CATALOG.get(from) else {
            return false;
        };
        let better = Pinned::default().run(|| better_in_every_way(old, None));
        better.iter().any(|def| def.id == to) && !better.iter().any(|def| format.holds(def.set))
    }

    /// What `reduced` may make outside the format (R6369000): a Marketplace buy (R1853001), a better Unit where
    /// the format holds none, and what it newly generates while a card of `GENERATES_OUTSIDE` or outside the
    /// format runs or resolves.
    fn made_outside(format: Format, before: &GameState, reduced: &ReduceResult) -> Vec<String> {
        let mut made: Vec<String> = reduced
            .events
            .iter()
            .filter_map(|event| match event {
                GameEvent::MarketBought { def_id, .. } => Some(def_id.clone()),
                GameEvent::Transformed { from_def_id, to_def_id, .. } => {
                    better_only_outside(format, from_def_id, to_def_id).then(|| to_def_id.clone())
                }
                _ => None,
            })
            .collect();
        let may_make_outside = |state: &GameState, def_id: &str| {
            GENERATES_OUTSIDE.contains(&def_id)
                || Pinned::default()
                    .run(|| jackioh_engine::catalog::find_def(Some(state), def_id))
                    .is_some_and(|def| !format.holds(def.set))
        };
        let ran = reduced.events.iter().any(|event| match event {
            GameEvent::HookResolving { def_id, .. } => may_make_outside(&reduced.state, def_id),
            _ => false,
        });
        let resolving = [PlayerId::P1, PlayerId::P2]
            .into_iter()
            .flat_map(|seat| &before.players[seat].resolving)
            .any(|card| may_make_outside(before, &card.def_id));
        if ran || resolving {
            let had: BTreeSet<String> = generated(before).into_iter().map(|(id, _)| id).collect();
            made.extend(
                generated(&reduced.state).into_iter().map(|(id, _)| id).filter(|id| !had.contains(id)),
            );
        }
        made
    }

    fn row_of(seed: &str, decks: &(Vec<String>, Vec<String>), format: Format) -> MatchRow {
        serde_json::from_value(json!({
            "id": "r6370000-real",
            "seed": seed,
            "players": ["p-one", "p-two"],
            "decks": [decks.0, decks.1],
            "catalogVersion": jackioh_cards::catalog_version(),
            "status": "live",
            "createdAt": 0,
            "finishedAt": null,
            "clocks": {
                "turnDeadline": null,
                "promptDeadline": null,
                "graceDeadline": { "p1": null, "p2": null },
                "ceilingAt": 0,
            },
            "format": format,
        }))
        .expect("a match row")
    }

    #[test]
    fn r6370000_a_format_game_deals_and_generates_in_its_format_and_folds_to_its_hash() {
        jackioh_cards::register_all();
        let pinned = Pinned::default();
        let mut seen_generated = 0;
        for format in Format::ALL {
            let seed = format!("r6370000-real-{format}");
            let mut exempt = named_in(*format);
            let decks = (
                deal_random_deck_in(&format!("{seed}:p1-deck"), None, Some(*format)),
                deal_random_deck_in(&format!("{seed}:p2-deck"), None, Some(*format)),
            );
            for id in decks.0.iter().chain(&decks.1) {
                let set = jackioh_cards::CATALOG.get(id).expect("a catalog card").set;
                assert!(format.holds(set), "{format}: dealt {id} is of {set}");
            }
            let dealt = Some(jackioh_engine::PLAYER_IDS.to_vec());
            let args = create_game_args(&seed, &decks, None, None, dealt, None, Some(*format));
            let mut state = begin_game(pinned, &create_game(pinned, &args)).state;
            assert_eq!(state.format, Some(*format));
            let mut rng = Rng::new(&format!("{seed}:walk"), 0);
            let mut log: Vec<Action> = Vec::new();
            while log.len() < 600 && snapshot(&state).result.is_none() {
                let at = snapshot(&state);
                let player =
                    at.pending_for.or_else(|| at.mulligan_owed.first().copied()).unwrap_or(at.active);
                let options: Vec<ActionBody> = legal_actions(pinned, &state, player)
                    .into_iter()
                    .filter(|body| !NEVER_CHOOSE.contains(&body.action_type().as_str()))
                    .filter(|body| !generates_outside_its_format(&state, player, body))
                    .collect();
                let plays: Vec<ActionBody> =
                    options.iter().filter(|body| !matches!(body, ActionBody::EndTurn)).cloned().collect();
                let pool = if plays.is_empty() { &options } else { &plays };
                let Some(choice) = rng.pick(pool).cloned() else { break };
                let action = Action::new(choice, player, format!("r6370000-{}", log.len()));
                let result = reduce(pinned, &state, &action);
                if result.error.is_some() {
                    continue;
                }
                exempt.extend(made_outside(*format, &state, &result));
                state = result.state;
                log.push(action);
                for (id, set) in generated(&state).into_iter().filter(|(id, _)| !exempt.contains(id)) {
                    assert!(format.holds(set), "{format}: generated {id} is of {set} after {:?}", log.last());
                    seen_generated += 1;
                }
            }
            // The server's fold of the stored row (its rebuild, replay, reaper and record) is the live game.
            let row = row_of(&seed, &decks, *format);
            let folded = fold(pinned, &stored_fold_args(&row, log.clone(), Some(QueueMode::Random)));
            assert_eq!(hash_state(&folded.state), hash_state(&state), "{format}: the fold matches");
            assert_eq!(folded.state.format, Some(*format), "{format}: the fold plays the format");
        }
        assert!(seen_generated > 0, "the walk generated no card, so it proved nothing");
    }
}
