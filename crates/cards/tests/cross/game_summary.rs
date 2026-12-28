//! SPEC §9.11, R376: engine `summarize_game` over real cards (SPEC §10.7, §10.5, §2.4). Oracles for opening hands (The Coin,
//! R943, R2089000), plays (R448, R449, R1147000, R1183002, #23, #96, #18) and draws/burns (R4, #21, #90).

use jackioh_cards::{CATALOG, register_all};
use jackioh_engine::catalog::deckable;
use jackioh_engine::collect_events;
use jackioh_engine::testkit::*;

/// The decks deal from every set that ships (#1884, #2250).
const GAMES: i32 = 100;
/// #848: the most games played looking for each kind of play (`GAMES` at least).
const GAMES_MAX: i32 = 300;
const MAX_ACTIONS: usize = 3000;
const MY_PAWN: &str = "core-096";
/// C #23 Devil's Pact, the one card whose Activate installs a `replacePlays` (R449).
const REPLACER: &str = "classic-023";

/// Every catalog id a deck may hold (no Token, no card only a rule makes, a set that ships, R1420, R5497000), sorted.
fn pool() -> Vec<String> {
    let mut ids: Vec<String> =
        CATALOG.iter().filter(|(_, def)| deckable(def)).map(|(id, _)| id.clone()).collect();
    ids.sort();
    ids
}

/// The two decks a game deals, `size` each, off a shuffle of `pool()`; a Core card and its Legacy card may share a deck (R2511001).
fn deal(shuffled: &[String], size: usize) -> (Vec<String>, Vec<String>) {
    (shuffled[..size].to_vec(), shuffled[size..size * 2].to_vec())
}

fn hand(state: &GameState, player: PlayerId) -> Vec<String> {
    state.players[player]
        .hand
        .iter()
        .filter(|card| card.created != Some(true))
        .map(|card| card.def_id.clone())
        .collect()
}

fn sorted(ids: &[String]) -> Vec<String> {
    let mut out = ids.to_vec();
    out.sort();
    out
}

struct Drawn {
    player: PlayerId,
    instance_id: String,
    def_id: String,
    created: bool,
}

struct DrawsKept {
    kept: PerPlayer<Vec<String>>,
    burns: i32,
    casts: i32,
}

fn fate_instance_id(event: &GameEvent) -> Option<&str> {
    match event {
        GameEvent::AddedToHand { instance_id, .. }
        | GameEvent::Burned { instance_id, .. }
        | GameEvent::CardPlayed { instance_id, .. }
        | GameEvent::Countered { instance_id, .. }
        | GameEvent::Transformed { instance_id, .. } => Some(instance_id.as_str()),
        _ => None,
    }
}

/// an `addedToHand` names it, a `burned` does (R4), or it was cast on its draw (§2.4: its `cardPlayed`, or the `countered` or
/// `transformed` that took its place, R448, R449); a cast's choices are asked before its announce, so such a draw waits in `waiting`. A Created card reaching the hand is kept by no seat (R2089000).
fn draws_kept(
    events: &[GameEvent],
    from: usize,
    waiting: &mut Vec<Drawn>,
    created: &dyn Fn(&str) -> bool,
) -> DrawsKept {
    let mut kept: PerPlayer<Vec<String>> = PerPlayer::new(Vec::new(), Vec::new());
    let mut burns = 0;
    let mut casts = 0;
    for event in events.iter().skip(from) {
        if let GameEvent::Drawn { player, instance_id, def_id, .. } = event {
            waiting.push(Drawn {
                player: *player,
                instance_id: instance_id.clone(),
                def_id: def_id.clone(),
                created: created(instance_id),
            });
            continue;
        }
        let Some(instance_id) = fate_instance_id(event) else {
            continue;
        };
        let Some(at) = waiting.iter().position(|drawn| drawn.instance_id == instance_id) else {
            continue;
        };
        let drawn = waiting.remove(at);
        match event {
            GameEvent::AddedToHand { .. } if !drawn.created => kept[drawn.player].push(drawn.def_id),
            GameEvent::AddedToHand { .. } => {}
            GameEvent::Burned { .. } => burns += 1,
            _ => casts += 1,
        }
    }
    DrawsKept { kept, burns, casts }
}

fn subsequence(part: &[String], whole: &[String]) -> bool {
    let mut at = 0;
    for id in whole {
        if at < part.len() && part[at] == *id {
            at += 1;
        }
    }
    at == part.len()
}

/// A play is open while its card waits in the resolving zone (§10.5), which a prompt can hold past its action (R449). Before its announce a `transformed` is step 3's replacement (R449); after it a `countered` takes the play back.
struct Play {
    id: String,
    def_id: String,
    radiant: bool,
    created: bool,
    placed: bool,
    open: bool,
    announced: bool,
}

fn open_play(plays: &PerPlayer<Vec<Play>>, instance_id: &str) -> Option<(PlayerId, usize)> {
    PLAYER_IDS.into_iter().find_map(|seat| {
        plays[seat].iter().position(|play| play.open && play.id == instance_id).map(|at| (seat, at))
    })
}

mod summarize_game_over_real_cards_s9_11 {
    use super::*;

    #[test]
    fn r376_r1147000_reads_opening_hands_plays_their_faces_and_casts_off_real_games_as_the_state_and_the_log_show_them()
     {
        register_all();
        let pool = pool();
        let size = DECK_SIZE as usize;
        let mut pawn_games = 0;
        let mut casts = 0;
        let mut burns = 0;
        let mut draw_casts = 0;
        let mut countered_plays = 0;
        let mut replaced_plays = 0;
        let mut radiant_plays = 0;
        let mut created_plays = 0;

        let mut games = 0;
        for n in 1..=GAMES_MAX {
            let seen = [
                casts > 0,
                countered_plays > 0,
                replaced_plays > 0,
                draw_casts > 0,
                burns > 0,
                radiant_plays > 0,
                created_plays > 0,
            ];
            if n > GAMES && seen.iter().all(|kind| *kind) {
                break;
            }
            games = n;
            let seed = format!("summary-cards-{n}");
            let shuffled = create_rng(&format!("summary-cards-decks-{n}"), 0).shuffle(&pool);
            let mut decks: (Vec<String>, Vec<String>) = deal(&shuffled, size);
            // A replaced play needs a Devil's Pact dealt, played and Activated, rare in a random deal: past
            // `GAMES` with none seen, each deck holds one, so where the pool's rolls land moves no assertion (R380).
            if n > GAMES && replaced_plays == 0 {
                decks.0[0] = REPLACER.to_string();
                decks.1[0] = REPLACER.to_string();
            }
            let mut policy = create_rng(&format!("summary-cards-policy-{n}"), 0);

            let mut state = begin_game(&create_game(&CreateGameOptions {
                seed: seed.clone(),
                decks: decks.clone(),
                ..CreateGameOptions::default()
            }))
            .state;
            let mut log: Vec<Action> = Vec::new();
            let mut plays: PerPlayer<Vec<Play>> = PerPlayer::new(Vec::new(), Vec::new());
            let mut drawn: PerPlayer<Vec<String>> = PerPlayer::new(Vec::new(), Vec::new());
            let mut opening: Option<PerPlayer<Vec<String>>> = None;
            let mut begun = false;
            let mut pawn = false;
            let mut cast_ids: Vec<String> = Vec::new();
            let mut unplaced: IndexSet<String> = IndexSet::new();
            let mut waiting: Vec<Drawn> = Vec::new();

            while state.result.is_none() && log.len() < MAX_ACTIONS {
                let player = seat_to_act(&state).unwrap_or_else(|| panic!("{seed}: no seat to act"));
                let Some(chosen) = subsystems::choose_action(&state, player, &mut policy) else {
                    panic!("{seed}: no action for {}", player.as_str());
                };
                let action = Action::new(chosen, player, format!("g{}", log.len()));
                if let ActionBody::Play { instance_id, .. } = &action.body
                    && let Some(card) =
                        state.players[player].hand.iter().find(|instance| instance.id == *instance_id)
                {
                    plays[player].push(Play {
                        id: card.id.clone(),
                        def_id: card.def_id.clone(),
                        radiant: card.radiant,
                        created: card.created == Some(true),
                        placed: false,
                        open: true,
                        announced: false,
                    });
                }
                let result = reduce(&state, &action);
                if let Some(error) = &result.error {
                    panic!("{seed}: {} refused: {error}", action.action_type());
                }
                let events: &[GameEvent] = &result.events;
                // R943: whether a card is Created, as the step left it or found it (one in neither was made and gone in the step).
                let created = |id: &str| {
                    find_instance(&result.state, id)
                        .or_else(|| find_instance(&state, id))
                        .is_none_or(|card| card.created == Some(true))
                };
                // Cards this step added to a hand; one a Counter sent there is its countering player's cast, no play (R831001).
                let stolen_here: Vec<&str> =
                    collect_events!(events, GameEvent::Countered { instance_id, .. } => instance_id.as_str());
                let mut added_here: Vec<&str> = Vec::new();
                // Radiant changes so far in the step: a hand trigger's later cast is played on its face by then (R1147000).
                let mut radiant_here: IndexMap<String, bool> = IndexMap::new();
                // Cards a replacement replaced this step, by new id (R449).
                let mut replaced_here: IndexMap<String, String> = IndexMap::new();
                for event in events {
                    match event {
                        GameEvent::AddedToHand { instance_id, .. }
                            if !stolen_here.contains(&instance_id.as_str()) =>
                        {
                            added_here.push(instance_id)
                        }
                        GameEvent::CardAnnounced { instance_id, .. } => {
                            if let Some((seat, at)) = open_play(&plays, instance_id) {
                                plays[seat][at].announced = true;
                            }
                        }
                        GameEvent::Transformed { instance_id, new_instance_id, to_def_id, .. } => {
                            if open_play(&plays, instance_id).is_none() {
                                replaced_here.insert(new_instance_id.clone(), instance_id.clone());
                            }
                            if let Some((seat, at)) = open_play(&plays, instance_id)
                                && !plays[seat][at].announced
                            {
                                plays[seat][at].id = new_instance_id.clone();
                                plays[seat][at].def_id = to_def_id.clone();
                                plays[seat][at].radiant =
                                    find_instance(&result.state, new_instance_id).is_some_and(|c| c.radiant);
                                plays[seat][at].created = true;
                                replaced_plays += 1;
                            }
                        }
                        GameEvent::RadiantSet { instance_id, .. } => {
                            radiant_here.insert(instance_id.clone(), true);
                            if let Some((seat, at)) = open_play(&plays, instance_id)
                                && !plays[seat][at].placed
                            {
                                plays[seat][at].radiant = true;
                            }
                        }
                        GameEvent::Deradianted { instance_id, .. } => {
                            radiant_here.insert(instance_id.clone(), false);
                            if let Some((seat, at)) = open_play(&plays, instance_id)
                                && !plays[seat][at].placed
                            {
                                plays[seat][at].radiant = false;
                            }
                        }
                        GameEvent::CardPlayed {
                            player: caster,
                            instance_id,
                            def_id,
                            former_id,
                            on_draw,
                            from,
                            ..
                        } => {
                            if let Some((seat, at)) = open_play(&plays, instance_id)
                                .or_else(|| former_id.as_deref().and_then(|id| open_play(&plays, id)))
                            {
                                plays[seat][at].placed = true;
                            // R2179002: a card cast on its draw is no play though it stood in the hand as the step began (a Trade
                            // shuffles it in and draws it back). R831001: nor is one a Counter sent to a hand this step. A (0) Spell
                            // played again from the graveyard is the graveyard's (R454).
                            } else if *on_draw != Some(true)
                                && from.is_none()
                                && !stolen_here.contains(&instance_id.as_str())
                                && let Some(card) = state.players[*caster]
                                    .hand
                                    .iter()
                                    .find(|card| {
                                        card.id == *instance_id
                                            || replaced_here.get(instance_id) == Some(&card.id)
                                    })
                                    .or_else(|| {
                                        added_here
                                            .contains(&instance_id.as_str())
                                            .then(|| find_instance(&result.state, instance_id))
                                            .flatten()
                                    })
                            {
                                // A card cast from the hand it stood in as the step began, or that the step added to it, is a play with
                                // no `play` logged: M+ #17's hand trigger (R1180005). A Created one made Radiant in the step is played
                                // Radiant (R2368000); one a replacement replaced is its new card, Created (R449, R943).
                                let replaced = replaced_here.contains_key(instance_id);
                                if replaced {
                                    replaced_plays += 1;
                                }
                                plays[*caster].push(Play {
                                    id: card.id.clone(),
                                    def_id: def_id.clone(),
                                    radiant: if replaced {
                                        find_instance(&result.state, instance_id).is_some_and(|c| c.radiant)
                                    } else {
                                        radiant_here.get(instance_id).copied().unwrap_or(card.radiant)
                                    },
                                    created: replaced || card.created == Some(true),
                                    placed: true,
                                    open: false,
                                    announced: true,
                                });
                            }
                        }
                        GameEvent::GameOver { .. } => {
                            for seat in PLAYER_IDS {
                                plays[seat].retain(|play| !(play.open && !play.placed));
                            }
                        }
                        GameEvent::Discarded { instance_id, .. } => {
                            if let Some((seat, at)) = open_play(&plays, instance_id)
                                && !plays[seat][at].announced
                            {
                                plays[seat].remove(at);
                            }
                        }
                        GameEvent::Countered { instance_id, player: countered, .. } => {
                            if let Some((seat, at)) = open_play(&plays, instance_id)
                                && plays[seat][at].announced
                            {
                                let list = &mut plays[*countered];
                                if seat == *countered {
                                    list.remove(at);
                                } else {
                                    list.pop();
                                }
                                countered_plays += 1;
                            }
                        }
                        _ => {}
                    }
                }
                for seat in PLAYER_IDS {
                    let resolving: IndexSet<&str> =
                        result.state.players[seat].resolving.iter().map(|card| card.id.as_str()).collect();
                    for play in plays[seat].iter_mut() {
                        play.open = play.open && resolving.contains(play.id.as_str());
                    }
                }
                // M+ #18's autopilot (R1183002) plays the rest of a turn with no `play` logged, as My Pawn's does.
                if events.iter().any(|event| {
                    matches!(event, GameEvent::TrapFired { def_id, .. } if def_id == MY_PAWN)
                        || matches!(event, GameEvent::AutopilotEngaged { .. })
                }) {
                    pawn = true;
                }
                // A cast on its draw is a `cardPlayed` naming a drawn card before any hand took it; its announce comes between (R448), its choices maybe first (R70).
                for event in events {
                    match event {
                        GameEvent::Drawn { instance_id, .. } => {
                            unplaced.insert(instance_id.clone());
                        }
                        GameEvent::AddedToHand { instance_id, .. }
                        | GameEvent::Burned { instance_id, .. } => {
                            unplaced.shift_remove(instance_id);
                        }
                        GameEvent::CardPlayed { instance_id, def_id, .. }
                            if unplaced.shift_remove(instance_id) =>
                        {
                            cast_ids.push(def_id.clone());
                        }
                        _ => {}
                    }
                }
                let from = if begun {
                    Some(0)
                } else {
                    events.iter().position(|event| matches!(event, GameEvent::TurnStarted { .. }))
                };
                if let Some(from) = from {
                    let step = draws_kept(events, from, &mut waiting, &created);
                    if !begun
                        && state.phase == Phase::Mulligan
                        && result.state.phase != Phase::Mulligan
                        && result.state.turn == 1
                    {
                        let mut p1 = hand(&result.state, PlayerId::P1);
                        for card in &step.kept.p1 {
                            let at = p1.iter().rposition(|id| id == card).or_else(|| p1.len().checked_sub(1));
                            if let Some(at) = at {
                                p1.remove(at);
                            }
                        }
                        // A card turn 1 took from a hand was in the opening hand: #21, cast on its draw, discards one (§2.4).
                        let mut p2 = hand(&result.state, PlayerId::P2);
                        let drawn_here: Vec<&String> = collect_events!(events[from..], GameEvent::Drawn { instance_id, .. } => instance_id);
                        for event in &events[from..] {
                            if let GameEvent::Discarded { instance_id, def_id, owner, .. } = event
                                && !drawn_here.contains(&instance_id)
                                && !created(instance_id)
                            {
                                match owner {
                                    PlayerId::P1 => p1.push(def_id.clone()),
                                    PlayerId::P2 => p2.push(def_id.clone()),
                                }
                            }
                        }
                        // A card turn 1 added to a hand with no draw, still held, was in no opening hand (§2.4).
                        for event in &events[from..] {
                            if let GameEvent::AddedToHand { player, instance_id, def_id, .. } = event
                                && !drawn_here.contains(&instance_id)
                                && !created(instance_id)
                                && result.state.players[*player]
                                    .hand
                                    .iter()
                                    .any(|card| card.id == *instance_id)
                            {
                                let held = match player {
                                    PlayerId::P1 => &mut p1,
                                    PlayerId::P2 => &mut p2,
                                };
                                if let Some(at) = held.iter().rposition(|id| id == def_id) {
                                    held.remove(at);
                                }
                            }
                        }
                        opening = Some(PerPlayer::new(p1, p2));
                    }
                    begun = true;
                    drawn.p1.extend(step.kept.p1);
                    drawn.p2.extend(step.kept.p2);
                    burns += step.burns;
                    draw_casts += step.casts;
                }
                log.push(action);
                state = result.state;
            }
            let Some(end) = state.result else {
                panic!("{seed} did not finish");
            };
            if let Some(card) = waiting.first() {
                panic!(
                    "{seed}: {} ({}) was drawn and then nothing became of it",
                    card.def_id, card.instance_id
                );
            }

            let summary = summarize_game(&FoldArgs {
                seed: seed.clone(),
                decks: decks.clone(),
                log: log.clone(),
                ..FoldArgs::default()
            });
            let Some(summary) = summary else {
                panic!("{seed} has no summary");
            };
            assert_eq!(summary.winner, end.winner, "{seed}");
            assert_eq!(summary.reason, end.reason, "{seed}");
            assert_eq!(summary.turns, state.turn, "{seed}");
            assert_eq!(summary.first, PlayerId::P1, "{seed}");

            if let Some(opening) = &opening {
                assert_eq!(sorted(&summary.seats.p1.opening), sorted(&opening.p1), "{seed}");
                assert_eq!(sorted(&summary.seats.p2.opening), sorted(&opening.p2), "{seed}");
            }
            // §2.1, R244: The Coin goes to the seat going second, after its mulligan; R2089000: it is Created, in no opening hand.
            for player in PLAYER_IDS {
                assert!(!summary.seats[player].opening.iter().any(|id| id == COIN_DEF_ID), "{seed}");
            }
            let p2 = &summary.seats.p2;
            assert!(
                p2.created_used.iter().flatten().any(|used| used.card == COIN_DEF_ID)
                    || p2.created_unused.iter().flatten().any(|id| id == COIN_DEF_ID),
                "{seed}"
            );

            for player in PLAYER_IDS {
                assert_eq!(summary.seats[player].drawn, drawn[player], "{seed} {}", player.as_str());
                let seat = &summary.seats[player];
                let (made, dealt): (Vec<&Play>, Vec<&Play>) =
                    plays[player].iter().partition(|play| play.created);
                let logged: Vec<String> = dealt.iter().map(|play| play.def_id.clone()).collect();
                let logged_made: Vec<String> = made.iter().map(|play| play.def_id.clone()).collect();
                let created_played: Vec<String> =
                    seat.created_played.iter().flatten().map(|play| play.card.clone()).collect();
                if pawn {
                    assert!(subsequence(&logged, &seat.played), "{seed} {}", player.as_str());
                    assert!(subsequence(&logged_made, &created_played), "{seed} {}", player.as_str());
                } else {
                    assert_eq!(seat.played, logged, "{seed} {}", player.as_str());
                    let expected_radiant: Vec<bool> = dealt.iter().map(|play| play.radiant).collect();
                    assert_eq!(
                        seat.played_radiant.clone().unwrap_or_default(),
                        expected_radiant,
                        "{seed} {}",
                        player.as_str()
                    );
                    radiant_plays += expected_radiant.iter().filter(|&&r| r).count();
                    assert_eq!(created_played, logged_made, "{seed} {}", player.as_str());
                    let made_radiant: Vec<bool> =
                        seat.created_played.iter().flatten().map(|play| play.radiant).collect();
                    assert_eq!(
                        made_radiant,
                        made.iter().map(|play| play.radiant).collect::<Vec<bool>>(),
                        "{seed} {}",
                        player.as_str()
                    );
                }
                created_plays += made.len();
            }
            if pawn {
                pawn_games += 1;
            }
            casts += cast_ids.len();
        }

        assert!(casts > 0);
        assert!(countered_plays > 0);
        assert!(replaced_plays > 0);
        assert!(draw_casts > 0);
        assert!(burns > 0);
        assert!(radiant_plays > 0);
        assert!(created_plays > 0);
        assert!(pawn_games < games / 2);
    }
}

mod r831001_a_stolen_cast_is_no_play {
    use super::*;

    const SPELL: &str = "traininggrounds-042"; // Legacy: Stockpile: a Spell Palantir answers (R7203003)
    const PALANTIR: &str = "classic-004"; // Palantir: steals the opponent's Spell and casts it (R3139000).

    fn act(state: &GameState, log: &mut Vec<Action>, body: Value) -> GameState {
        let mut action = body;
        action["nonce"] = json!(format!("palantir-summary-{}", log.len()));
        let action: Action = json_as(action);
        let result = reduce(state, &action);
        if let Some(error) = result.error {
            panic!("{error}");
        }
        log.push(action);
        result.state
    }

    fn first_of(state: &GameState, player: PlayerId, def_id: &str) -> Option<String> {
        state.players[player].hand.iter().find(|card| card.def_id == def_id).map(|card| card.id.clone())
    }

    fn end_turn(state: GameState, log: &mut Vec<Action>, player: PlayerId) -> GameState {
        // R82: a turn with nothing left to do has ended.
        if state.active != player || state.result.is_some() {
            return state;
        }
        act(&state, log, json!({ "type": "endTurn", "playerId": player }))
    }

    fn game(seed: &str, decks: &(Vec<String>, Vec<String>)) -> Option<(Vec<Action>, String)> {
        let mut state = begin_game(&create_game(&CreateGameOptions {
            seed: seed.to_string(),
            decks: decks.clone(),
            ..CreateGameOptions::default()
        }))
        .state;
        first_of(&state, PlayerId::P2, PALANTIR)?;
        let mut log: Vec<Action> = Vec::new();
        for player in [PlayerId::P1, PlayerId::P2] {
            let keep: Vec<String> = state.players[player].hand.iter().map(|card| card.id.clone()).collect();
            state = act(&state, &mut log, json!({ "type": "mulligan", "keep": keep, "playerId": player }));
        }
        state = end_turn(state, &mut log, PlayerId::P1);
        let coin = first_of(&state, PlayerId::P2, COIN_DEF_ID)?;
        state = act(&state, &mut log, json!({ "type": "play", "instanceId": coin, "playerId": "p2" }));
        let palantir = first_of(&state, PlayerId::P2, PALANTIR)?;
        state = act(
            &state,
            &mut log,
            json!({ "type": "play", "instanceId": palantir, "zone": { "row": "backrow", "lane": 1 }, "playerId": "p2" }),
        );
        state = end_turn(state, &mut log, PlayerId::P2);
        let spell = first_of(&state, PlayerId::P1, SPELL)?;
        state = act(&state, &mut log, json!({ "type": "play", "instanceId": spell, "playerId": "p1" }));
        assert!(state.players.p2.graveyard.iter().any(|card| card.id == spell), "{seed}");
        state = act(&state, &mut log, json!({ "type": "concede", "playerId": "p1" }));
        assert!(state.result.is_some());
        Some((log, spell))
    }

    #[test]
    fn r376_r831001_the_spell_palantir_steals_and_casts_is_neither_seat_s_play() {
        register_all();
        let units: Vec<String> = pool()
            .into_iter()
            .filter(|id| {
                CATALOG.get(id).is_some_and(|def| {
                    def.type_ == CardType::Unit && matches!(def.cost, CardCost::Fixed(cost) if cost >= 3)
                })
            })
            .take(DECK_SIZE as usize - 1)
            .collect();
        let deck = |first: &str| -> Vec<String> {
            std::iter::once(first.to_string()).chain(units.iter().cloned()).collect()
        };
        let decks = (deck(SPELL), deck(PALANTIR));
        let found = (0..300).find_map(|n| {
            let seed = format!("summary-palantir-{n}");
            game(&seed, &decks).map(|(log, _)| (seed, log))
        });
        let Some((seed, log)) = found else {
            panic!("a seed below 300 deals the Legacy: Stockpile and Palantir in time");
        };

        let Some(summary) = summarize_game(&FoldArgs { seed, decks, log, ..FoldArgs::default() }) else {
            panic!("a finished game has a summary");
        };
        // p1's play was countered (R448); p2 cast it: no play either.
        assert!(summary.seats.p1.played.is_empty());
        assert_eq!(summary.seats.p2.played, [PALANTIR]);
        let cards = |uses: &Option<Vec<CreatedUse>>| -> Vec<String> {
            uses.iter().flatten().map(|used| used.card.clone()).collect()
        };
        assert_eq!(cards(&summary.seats.p2.created_used), [COIN_DEF_ID]);
        assert_eq!(cards(&summary.seats.p2.created_played), [COIN_DEF_ID]);
        assert_eq!(summary.seats.p1.created_used, None);
    }
}

mod r1256000_per_seat_counts {
    use super::*;

    const SHEEPISH: &str = "core-041"; // Sheepish: set face-down, fires when the opponent plays a Unit
    const VANILLA: &str = "core-008"; // Mr. Vanilla: Unit with no text.
    const GLOWY: &str = "core-026"; // Glowy Jelly Bean: make a card in your hand Radiant

    fn fatigue_pool() -> Vec<String> {
        let mut ids: Vec<String> = CATALOG
            .iter()
            .filter(|(_, def)| {
                deckable(def)
                    && def.type_ == CardType::Unit
                    && matches!(def.set, SetName::Core | SetName::Classic)
                    && !def.base.text.to_lowercase().contains("cast on draw")
                    && !def.radiant.text.to_lowercase().contains("cast on draw")
                    && !def.base.text.to_lowercase().contains("quickdraw")
                    && !def.radiant.text.to_lowercase().contains("quickdraw")
            })
            .map(|(id, _)| id.clone())
            .collect();
        ids.sort();
        ids
    }

    fn units_except(first: &str) -> Vec<String> {
        pool()
            .into_iter()
            .filter(|id| id != first && CATALOG.get(id).is_some_and(|def| def.type_ == CardType::Unit))
            .take(DECK_SIZE as usize - 1)
            .collect()
    }

    fn act(state: &GameState, log: &mut Vec<Action>, body: Value) -> GameState {
        let mut action = body;
        action["nonce"] = json!(format!("summary-counts-{}", log.len()));
        let action: Action = json_as(action);
        let result = reduce(state, &action);
        if let Some(error) = result.error {
            panic!("{error}");
        }
        log.push(action);
        result.state
    }

    fn act_body(state: &GameState, log: &mut Vec<Action>, body: ActionBody, player: PlayerId) -> GameState {
        let action = Action::new(body, player, format!("summary-counts-{}", log.len()));
        let result = reduce(state, &action);
        if let Some(error) = result.error {
            panic!("{error}");
        }
        log.push(action);
        result.state
    }

    fn mulligans(state: GameState, log: &mut Vec<Action>) -> GameState {
        let mut state = state;
        for player in [PlayerId::P1, PlayerId::P2] {
            let keep: Vec<String> = state.players[player].hand.iter().map(|card| card.id.clone()).collect();
            state = act(&state, log, json!({ "type": "mulligan", "keep": keep, "playerId": player }));
        }
        state
    }

    fn end_turn(state: GameState, log: &mut Vec<Action>, player: PlayerId) -> GameState {
        if state.active != player || state.result.is_some() {
            return state;
        }
        act(&state, log, json!({ "type": "endTurn", "playerId": player }))
    }

    fn hand_id(state: &GameState, player: PlayerId, def_id: &str) -> Option<String> {
        state.players[player].hand.iter().find(|card| card.def_id == def_id).map(|card| card.id.clone())
    }

    fn play_offer(state: &GameState, player: PlayerId, instance_id: &str) -> Option<ActionBody> {
        plays_in(state, player, instance_id).into_iter().next()
    }

    fn summarize(seed: String, decks: (Vec<String>, Vec<String>), log: Vec<Action>) -> GameSummary {
        summarize_game(&FoldArgs { seed, decks, log, ..FoldArgs::default() })
            .unwrap_or_else(|| panic!("a finished game has a summary"))
    }

    fn zeros(seat: &SeatSummary) {
        assert_eq!(seat.fatigue_draws, Some(0));
        assert_eq!(seat.fatigue_damage, Some(0));
        assert_eq!(seat.traps_set, Some(0));
        assert_eq!(seat.traps_fired, Some(0));
        assert_eq!(seat.position_switches, Some(0));
        assert_eq!(seat.radiant_upgrades, Some(0));
    }

    #[test]
    fn r1256000_fatigue_draws_and_damage_count_per_seat() {
        register_all();
        let pool = fatigue_pool();
        let size = DECK_SIZE as usize;
        assert!(pool.len() >= 2 * size, "need two distinct decks");
        let shuffled = create_rng("summary-fatigue-decks", 0).shuffle(&pool);
        let decks: (Vec<String>, Vec<String>) =
            (shuffled[..size].to_vec(), shuffled[size..size * 2].to_vec());
        let seed = "summary-fatigue".to_string();

        let mut state = begin_game(&create_game(&CreateGameOptions {
            seed: seed.clone(),
            decks: decks.clone(),
            ..CreateGameOptions::default()
        }))
        .state;
        let mut log: Vec<Action> = Vec::new();
        state = mulligans(state, &mut log);
        while state.result.is_none() && log.len() < MAX_ACTIONS {
            let player = seat_to_act(&state).expect("a seat to act");
            state = end_turn(state, &mut log, player);
        }
        let end = state.result.expect("an endTurn-only game fatigues out");
        // p1 opens on three cards, p2 on four (R2368000), so p2 takes the eighth hit (1+…+8 = 36 at 30 HP) first.
        assert_eq!(end.winner, Winner::P1);
        assert_eq!(end.reason, GameOverReason::HeroDeath);

        let summary = summarize(seed, decks, log);
        assert_eq!(summary.seats.p1.fatigue_draws, Some(7));
        assert_eq!(summary.seats.p1.fatigue_damage, Some(28));
        assert_eq!(summary.seats.p2.fatigue_draws, Some(8));
        assert_eq!(summary.seats.p2.fatigue_damage, Some(36));
        for seat in [&summary.seats.p1, &summary.seats.p2] {
            assert_eq!(seat.traps_set, Some(0));
            assert_eq!(seat.traps_fired, Some(0));
            assert_eq!(seat.position_switches, Some(0));
            assert_eq!(seat.radiant_upgrades, Some(0));
        }
    }

    fn trap_game(seed: &str, decks: &(Vec<String>, Vec<String>)) -> Option<Vec<Action>> {
        let mut state = begin_game(&create_game(&CreateGameOptions {
            seed: seed.to_string(),
            decks: decks.clone(),
            ..CreateGameOptions::default()
        }))
        .state;
        hand_id(&state, PlayerId::P1, SHEEPISH)?;
        hand_id(&state, PlayerId::P2, VANILLA)?;
        let mut log: Vec<Action> = Vec::new();
        state = mulligans(state, &mut log);
        let sheepish = hand_id(&state, PlayerId::P1, SHEEPISH)?;
        state = act_body(&state, &mut log, play_offer(&state, PlayerId::P1, &sheepish)?, PlayerId::P1);
        state = end_turn(state, &mut log, PlayerId::P1);
        let vanilla = hand_id(&state, PlayerId::P2, VANILLA)?;
        state = act_body(&state, &mut log, play_offer(&state, PlayerId::P2, &vanilla)?, PlayerId::P2);
        state = act(&state, &mut log, json!({ "type": "concede", "playerId": "p1" }));
        assert!(state.result.is_some());
        Some(log)
    }

    #[test]
    fn r1256000_a_trap_set_and_fired_counts_for_its_controller() {
        register_all();
        let deck = |first: &str| -> Vec<String> {
            std::iter::once(first.to_string()).chain(units_except(first)).collect()
        };
        let decks = (deck(SHEEPISH), deck(VANILLA));
        let found = (0..300).find_map(|n| {
            let seed = format!("summary-trap-{n}");
            trap_game(&seed, &decks).map(|log| (seed, log))
        });
        let Some((seed, log)) = found else {
            panic!("a seed below 300 deals the Sheepish and the Vanilla in time");
        };

        let summary = summarize(seed, decks, log);
        assert_eq!(summary.seats.p1.fatigue_draws, Some(0));
        assert_eq!(summary.seats.p1.fatigue_damage, Some(0));
        assert_eq!(summary.seats.p1.traps_set, Some(1));
        assert_eq!(summary.seats.p1.traps_fired, Some(1));
        assert_eq!(summary.seats.p1.position_switches, Some(0));
        assert_eq!(summary.seats.p1.radiant_upgrades, Some(0));
        zeros(&summary.seats.p2);
    }

    fn switch_game(seed: &str, decks: &(Vec<String>, Vec<String>)) -> Option<Vec<Action>> {
        let mut state = begin_game(&create_game(&CreateGameOptions {
            seed: seed.to_string(),
            decks: decks.clone(),
            ..CreateGameOptions::default()
        }))
        .state;
        hand_id(&state, PlayerId::P1, VANILLA)?;
        let mut log: Vec<Action> = Vec::new();
        state = mulligans(state, &mut log);
        let vanilla = hand_id(&state, PlayerId::P1, VANILLA)?;
        state = act_body(&state, &mut log, play_offer(&state, PlayerId::P1, &vanilla)?, PlayerId::P1);
        state = end_turn(state, &mut log, PlayerId::P1);
        state = end_turn(state, &mut log, PlayerId::P2);
        state = act(
            &state,
            &mut log,
            json!({ "type": "switchPosition", "instanceId": vanilla, "playerId": "p1" }),
        );
        state = act(&state, &mut log, json!({ "type": "concede", "playerId": "p1" }));
        assert!(state.result.is_some());
        Some(log)
    }

    #[test]
    fn r1256000_a_position_switch_counts_for_the_unit_s_controller() {
        register_all();
        let deck = |first: &str| -> Vec<String> {
            std::iter::once(first.to_string()).chain(units_except(first)).collect()
        };
        let decks = (deck(VANILLA), deck(VANILLA));
        let found = (0..300).find_map(|n| {
            let seed = format!("summary-switch-{n}");
            switch_game(&seed, &decks).map(|log| (seed, log))
        });
        let Some((seed, log)) = found else {
            panic!("a seed below 300 deals the Vanilla in time");
        };

        let summary = summarize(seed, decks, log);
        assert_eq!(summary.seats.p1.position_switches, Some(1));
        assert_eq!(summary.seats.p1.fatigue_draws, Some(0));
        assert_eq!(summary.seats.p1.fatigue_damage, Some(0));
        assert_eq!(summary.seats.p1.traps_set, Some(0));
        assert_eq!(summary.seats.p1.traps_fired, Some(0));
        assert_eq!(summary.seats.p1.radiant_upgrades, Some(0));
        zeros(&summary.seats.p2);
    }

    fn glowy_game(seed: &str, decks: &(Vec<String>, Vec<String>)) -> Option<Vec<Action>> {
        let mut state = begin_game(&create_game(&CreateGameOptions {
            seed: seed.to_string(),
            decks: decks.clone(),
            ..CreateGameOptions::default()
        }))
        .state;
        hand_id(&state, PlayerId::P1, GLOWY)?;
        let mut log: Vec<Action> = Vec::new();
        state = mulligans(state, &mut log);
        state = end_turn(state, &mut log, PlayerId::P1);
        state = end_turn(state, &mut log, PlayerId::P2);
        state = end_turn(state, &mut log, PlayerId::P1);
        state = end_turn(state, &mut log, PlayerId::P2);
        let glowy = hand_id(&state, PlayerId::P1, GLOWY)?;
        let target = state.players[PlayerId::P1]
            .hand
            .iter()
            .find(|card| card.id != glowy)
            .map(|card| card.id.clone())?;
        state = act(
            &state,
            &mut log,
            json!({ "type": "play", "instanceId": glowy, "playerId": "p1",
                "targets": [{ "pick": "instance", "instanceId": target }] }),
        );
        state = act(&state, &mut log, json!({ "type": "concede", "playerId": "p1" }));
        assert!(state.result.is_some());
        Some(log)
    }

    #[test]
    fn r1256000_a_card_made_radiant_in_hand_counts_for_its_owner() {
        register_all();
        let deck = |first: &str| -> Vec<String> {
            std::iter::once(first.to_string()).chain(units_except(first)).collect()
        };
        let decks = (deck(GLOWY), deck(VANILLA));
        let found = (0..300).find_map(|n| {
            let seed = format!("summary-glowy-{n}");
            glowy_game(&seed, &decks).map(|log| (seed, log))
        });
        let Some((seed, log)) = found else {
            panic!("a seed below 300 deals the Bean in time");
        };

        let summary = summarize(seed, decks, log);
        assert_eq!(summary.seats.p1.radiant_upgrades, Some(1));
        assert_eq!(summary.seats.p1.fatigue_draws, Some(0));
        assert_eq!(summary.seats.p1.fatigue_damage, Some(0));
        assert_eq!(summary.seats.p1.traps_set, Some(0));
        assert_eq!(summary.seats.p1.traps_fired, Some(0));
        assert_eq!(summary.seats.p1.position_switches, Some(0));
        zeros(&summary.seats.p2);
    }
}

mod r2089000_created_cards {
    use super::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const VANILLA: &str = "core-008"; // Mr. Vanilla: Unit with no text.
    const DUPLICATING: &str = "core-012"; // Duplicating Felinors: Cry: Summon a copy of this.
    const TOKEN_MAKER: &str = "core-015"; // Me and Mr Token: Cry: Summon a Rush Token.
    const RUSH_TOKEN: &str = "core-t-rush";
    const FLOOD: &str = "core-017"; // Flood: Bounce all Units.
    const RECYCLING: &str = "core-039"; // Recycling Initiative: a Spell, end of turn: copies of the cards played go to the hand
    const SHADE_IRIS: &str = "meditative-028"; // Shade-iris: Cry: Ancient Curses into the opponent's deck.
    const CURSE: &str = "meditative-028-1"; // Ancient Curse: Spell token, Cast on draw: take damage.
    const FATE: &str = "meditative-026"; // Alternate Fate: a Field Spell, end of turn: a Mana Well into every empty backrow.
    const WELL: &str = "core-006";

    fn step(reader: &mut SummaryReader, s: &mut Scenario, verb: impl FnOnce(&mut Scenario)) {
        let before = s.state().clone();
        let from = s.events().len();
        verb(s);
        reader.step(&before, s.last_action(), &s.events()[from..], s.state());
    }

    fn used(card: &str, turn: i32, radiant: bool) -> CreatedUse {
        CreatedUse { card: card.to_string(), turn, radiant, variant: None, source: None }
    }

    /// R4672001: a `createdUsed` entry names its maker.
    fn made(card: &str, turn: i32, radiant: bool, source: Option<(&str, bool)>) -> CreatedUse {
        CreatedUse {
            source: source.map(|(card, radiant)| MadeBy { card: card.to_string(), radiant }),
            ..used(card, turn, radiant)
        }
    }

    fn cards(uses: &Option<Vec<CreatedUse>>) -> Vec<String> {
        uses.iter().flatten().map(|used| used.card.clone()).collect()
    }

    fn created_in_hand(s: &Scenario, player: PlayerId, def_id: &str) -> CardInstance {
        s.hand(player)
            .into_iter()
            .find(|card| card.def_id == def_id && card.created == Some(true))
            .unwrap_or_else(|| panic!("a Created {def_id} in {}'s hand", player.as_str()))
    }

    #[test]
    fn r2089000_a_token_an_effect_summons_is_its_creator_s_used_card() {
        register_all();
        let mut s = scenario(json!({ "p1": { "hand": [TOKEN_MAKER] } }));
        let mut reader = SummaryReader::new(s.state());
        let turn = s.state().turn;

        step(&mut reader, &mut s, |s| {
            s.play(TOKEN_MAKER, json!({}));
        });

        let p1 = reader.seat(P1, vec![TOKEN_MAKER.to_string()]);
        assert_eq!(p1.played, [TOKEN_MAKER]);
        assert_eq!(p1.created_used, Some(vec![made(RUSH_TOKEN, turn, false, Some((TOKEN_MAKER, false)))]));
        assert_eq!(p1.created_played, None);
        assert_eq!(p1.created_unused, None);
        assert_eq!(reader.seat(P2, Vec::new()).created_used, None);
    }

    #[test]
    fn r2089000_a_created_card_added_to_its_creator_s_hand_and_played_is_no_deck_play() {
        register_all();
        let mut s = scenario(json!({ "p1": { "hand": [RECYCLING, VANILLA] } }));
        let mut reader = SummaryReader::new(s.state());

        step(&mut reader, &mut s, |s| {
            s.play(RECYCLING, json!({}));
        });
        step(&mut reader, &mut s, |s| {
            s.play(VANILLA, json!({}));
        });
        step(&mut reader, &mut s, |s| {
            s.end_turn();
        });
        assert_eq!(reader.seat(P1, Vec::new()).created_unused, Some(vec![VANILLA.to_string()]));
        step(&mut reader, &mut s, |s| {
            s.end_turn();
        });
        let copy = created_in_hand(&s, P1, VANILLA);
        let turn = s.state().turn;
        step(&mut reader, &mut s, |s| {
            s.play(copy, json!({}));
        });

        let p1 = reader.seat(P1, vec![RECYCLING.to_string(), VANILLA.to_string()]);
        assert_eq!(p1.played, [RECYCLING, VANILLA]);
        assert_eq!(p1.played_radiant, Some(vec![false, false]));
        assert_eq!(p1.created_used, Some(vec![made(VANILLA, turn, false, Some((RECYCLING, false)))]));
        assert_eq!(p1.created_played, Some(vec![used(VANILLA, turn, false)]));
        assert_eq!(p1.created_unused, None);
    }

    #[test]
    fn r2089000_a_created_copy_of_a_deck_card_leaves_the_deck_card_s_figures_unchanged() {
        register_all();
        let mut s = scenario(json!({
            "p1": { "hand": [DUPLICATING, { "def": DUPLICATING, "created": true, "radiant": true }] },
        }));
        let mut reader = SummaryReader::new(s.state());
        let turn = s.state().turn;
        let made = created_in_hand(&s, P1, DUPLICATING);
        step(&mut reader, &mut s, |s| {
            s.play(made, json!({}));
        });

        let mut p1 = reader.seat(P1, vec![DUPLICATING.to_string()]);
        assert!(p1.played.is_empty());
        assert_eq!(p1.created_played, Some(vec![used(DUPLICATING, turn, true)]));
        assert_eq!(cards(&p1.created_used), [DUPLICATING, DUPLICATING]);
        assert_eq!(p1.created_used.iter().flatten().next(), Some(&used(DUPLICATING, turn, true)));

        p1.opening = vec![DUPLICATING.to_string()];
        let record = |p1: SeatSummary| GameRecord {
            id: "r2089000-copy".to_string(),
            patch: "v0.0.1".to_string(),
            source: GameSource::Live,
            mode: GameMode::Bo1,
            pilots: PerPlayer::new(Pilot::Human, Pilot::Human),
            game: GameSummary {
                first: P1,
                winner: Winner::P1,
                reason: GameOverReason::HeroDeath,
                turns: turn,
                seats: PerPlayer::new(p1, SeatSummary::default()),
            },
            build: None,
            format: None,
        };
        let dealt_only =
            SeatSummary { created_used: None, created_unused: None, created_played: None, ..p1.clone() };
        let report = card_stats(&[record(p1)], &DEFAULT_CARD_STATS_FILTER);
        assert_eq!(report.cards, card_stats(&[record(dealt_only)], &DEFAULT_CARD_STATS_FILTER).cards);
        let [deck] = report.cards.as_slice() else {
            panic!("one deck card: {:?}", report.cards);
        };
        assert_eq!(deck.card, DUPLICATING);
        assert_eq!(deck.played.games, 0);
        assert_eq!(deck.drawn_not_played.games, 1);
        assert_eq!(deck.played_radiant.games, 0);
        let [made] = report.created.as_slice() else {
            panic!("one Created card: {:?}", report.created);
        };
        assert_eq!(made.card, DUPLICATING);
        assert_eq!((made.created_played.games, made.created_played.wins), (1, 1));
        assert_eq!(made.created_played_radiant.games, 1);
        assert_eq!(made.created_not_played.games, 0);
    }

    #[test]
    fn r2089000_an_ancient_curse_cast_on_its_draw_is_the_creating_seat_s() {
        register_all();
        let mut s = scenario(json!({
            "p1": { "hand": [SHADE_IRIS] },
            "p2": { "hand": [VANILLA] },
        }));
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(SHADE_IRIS, json!({}));
        });
        assert_eq!(reader.seat(P1, Vec::new()).created_unused, Some(vec![CURSE.to_string()]));
        assert_eq!(reader.seat(P2, Vec::new()).created_unused, None);
        assert!(s.events().iter().any(|event| matches!(
            event,
            GameEvent::ShuffledIn { player: P2, def_id, creator: Some(P1), .. } if def_id == CURSE
        )));
        for seat in [P1, P2] {
            let events = serde_json::to_string(&s.view(seat).events).expect("a view serializes");
            assert!(!events.contains("creator"), "{}'s view", seat.as_str());
        }

        step(&mut reader, &mut s, |s| {
            s.end_turn();
        });
        assert!(
            s.events().iter().any(
                |event| matches!(event, GameEvent::CardPlayed { player: P2, def_id, .. } if def_id == CURSE)
            ),
            "p2 cast the Curse on its draw"
        );
        let turn = s.state().turn;
        let p1 = reader.seat(P1, Vec::new());
        assert_eq!(p1.created_used, Some(vec![made(CURSE, turn, false, Some((SHADE_IRIS, false)))]));
        assert_eq!(p1.created_unused, None);
        let p2 = reader.seat(P2, Vec::new());
        assert!(p2.played.is_empty());
        assert!(p2.drawn.is_empty());
        assert_eq!(p2.created_used, None);
        assert_eq!(p2.created_played, None);
        assert_eq!(p2.created_unused, None);
    }

    #[test]
    fn r2089000_a_token_summoned_into_the_other_seat_s_backrow_is_its_summoner_s() {
        register_all();
        let mut s = scenario(json!({
            "p1": { "mana": 10, "hand": [FATE, VANILLA], "library": [VANILLA, VANILLA] },
            "p2": { "hand": [VANILLA], "library": [VANILLA, VANILLA] },
        }));
        let mut reader = SummaryReader::new(s.state());
        let turn = s.state().turn;
        step(&mut reader, &mut s, |s| {
            s.play(FATE, json!({}));
        });
        // p1's end of turn summons a Mana Well into every empty backrow (R942), each p1's Created card and Radiant (R9994009).
        step(&mut reader, &mut s, |s| {
            s.end_turn();
        });
        let wells = |player: PlayerId| {
            (1..=5).filter_map(|lane| s.backrow(player, lane)).filter(|card| card.def_id == WELL).count()
        };
        assert!(wells(P2) > 0, "a Well in p2's backrow");
        assert!(s.events().iter().any(|event| matches!(
            event,
            GameEvent::Summoned { player: P2, def_id, creator: Some(P1), .. } if def_id == WELL
        )));
        for seat in [P1, P2] {
            let events = serde_json::to_string(&s.view(seat).events).expect("a view serializes");
            assert!(!events.contains("creator"), "{}'s view", seat.as_str());
        }
        let p1 = reader.seat(P1, Vec::new());
        assert_eq!(
            p1.created_used,
            Some(vec![made(WELL, turn, true, Some((FATE, false))); wells(P1) + wells(P2)])
        );
        assert_eq!(p1.created_unused, None);
        let p2 = reader.seat(P2, Vec::new());
        assert_eq!(p2.created_used, None);
        assert_eq!(p2.created_unused, None);
    }

    #[test]
    fn r2089000_a_created_card_never_used_is_its_creator_s_not_used_card() {
        register_all();
        let mut s = scenario(json!({
            "p1": { "hand": [SHADE_IRIS] },
            "p2": { "library": [VANILLA, VANILLA] },
        }));
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(SHADE_IRIS, json!({}));
        });
        step(&mut reader, &mut s, |s| {
            s.act(ActionBody::Concede, P1, "p1 concedes");
        });
        assert!(s.state().result.is_some());

        let p1 = reader.seat(P1, Vec::new());
        assert_eq!(p1.created_unused, Some(vec![CURSE.to_string()]));
        assert_eq!(p1.created_used, None);
        let p2 = reader.seat(P2, Vec::new());
        assert_eq!(p2.created_unused, None);
        assert_eq!(p2.created_used, None);
    }

    #[test]
    fn r2089000_an_instance_used_bounced_and_used_again_counts_once() {
        register_all();
        let mut s = scenario(json!({
            "p1": { "mana": 10, "hand": [{ "def": VANILLA, "created": true }, FLOOD] },
        }));
        let mut reader = SummaryReader::new(s.state());
        let turn = s.state().turn;
        let vanilla = created_in_hand(&s, P1, VANILLA);
        step(&mut reader, &mut s, |s| {
            s.play(vanilla.clone(), json!({}));
        });
        step(&mut reader, &mut s, |s| {
            s.play(FLOOD, json!({}));
        });
        assert_eq!(s.card(vanilla.clone()).zone, Zone::Hand { player: P1 });
        step(&mut reader, &mut s, |s| {
            s.play(vanilla, json!({}));
        });

        let p1 = reader.seat(P1, vec![FLOOD.to_string()]);
        assert_eq!(p1.played, [FLOOD]);
        assert_eq!(p1.created_used, Some(vec![used(VANILLA, turn, false)]));
        assert_eq!(cards(&p1.created_played), [VANILLA, VANILLA]);
        assert_eq!(p1.created_unused, None);
    }

    fn act(state: &GameState, log: &mut Vec<Action>, body: ActionBody, player: PlayerId) -> GameState {
        let action = Action::new(body, player, format!("created-coin-{}", log.len()));
        let result = reduce(state, &action);
        if let Some(error) = result.error {
            panic!("{error}");
        }
        log.push(action);
        result.state
    }

    /// A game past both mulligans, with its log.
    pub(super) fn coin_start(seed: &str) -> (GameState, Vec<Action>, (Vec<String>, Vec<String>)) {
        register_all();
        let units: Vec<String> = pool()
            .into_iter()
            .filter(|id| CATALOG.get(id).is_some_and(|def| def.type_ == CardType::Unit))
            .take(DECK_SIZE as usize)
            .collect();
        let decks = (units.clone(), units);
        let mut state = begin_game(&create_game(&CreateGameOptions {
            seed: seed.to_string(),
            decks: decks.clone(),
            ..CreateGameOptions::default()
        }))
        .state;
        let mut log: Vec<Action> = Vec::new();
        for player in [P1, P2] {
            let keep: Vec<String> = state.players[player].hand.iter().map(|card| card.id.clone()).collect();
            state = act(&state, &mut log, ActionBody::Mulligan { keep }, player);
        }
        assert!(state.players.p2.hand.iter().any(|card| card.def_id == COIN_DEF_ID));
        (state, log, decks)
    }

    pub(super) fn coin_game() -> GameSummary {
        let seed = "created-coin".to_string();
        let (mut state, mut log, decks) = coin_start(&seed);
        state = act(&state, &mut log, ActionBody::Concede, P1);
        assert!(state.result.is_some());

        let Some(summary) = summarize_game(&FoldArgs { seed, decks, log, ..FoldArgs::default() }) else {
            panic!("a finished game has a summary");
        };
        summary
    }

    #[test]
    fn r2089000_the_coin_never_played_is_the_second_seat_s_created_card_not_used() {
        let summary = coin_game();
        let p2 = &summary.seats.p2;
        assert_eq!(p2.created_unused, Some(vec![COIN_DEF_ID.to_string()]));
        assert_eq!(p2.created_used, None);
        assert!(!p2.opening.iter().any(|id| id == COIN_DEF_ID));
        assert_eq!(summary.seats.p1.created_unused, None);
    }
}

/// R4279000: dealt cards an effect cast or summoned from their seat's own deck or hand count as played.
mod r4279000_cast_or_summoned {
    use super::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const VANILLA: &str = "core-008"; // Mr. Vanilla: a Human Unit with no text, so a tribal play.
    const FILLER: &str = "core-005"; // Stockpile: a Spell left in the deck.
    // Tatches the Totem: summons itself from your deck after a tribal card (from your hand through v0.6.7k, R4285004).
    const TATCHES: &str = "meditative-087";
    const TOMMY: &str = "classicplus-026"; // Tommy Tempo: a Unit cast on draw; it ends your turn.
    const HINDER: &str = "core-021"; // Hinder: a Spell cast on draw; then draw again.

    fn step(reader: &mut SummaryReader, s: &mut Scenario, verb: impl FnOnce(&mut Scenario)) {
        let before = s.state().clone();
        let from = s.events().len();
        verb(s);
        reader.step(&before, s.last_action(), &s.events()[from..], s.state());
    }

    fn cast(card: &str, turn: i32) -> CreatedUse {
        CreatedUse { card: card.to_string(), turn, radiant: false, variant: None, source: None }
    }

    fn list(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    fn figures(p1: SeatSummary, card: &str) -> CardStats {
        let record = GameRecord {
            id: "r4279000".to_string(),
            patch: "v0.0.1".to_string(),
            source: GameSource::Live,
            mode: GameMode::Bo1,
            pilots: PerPlayer::new(Pilot::Human, Pilot::Human),
            game: GameSummary {
                first: P1,
                winner: Winner::P1,
                reason: GameOverReason::HeroDeath,
                turns: 2,
                seats: PerPlayer::new(p1, SeatSummary::default()),
            },
            build: None,
            format: None,
        };
        card_stats(&[record], &DEFAULT_CARD_STATS_FILTER)
            .cards
            .into_iter()
            .find(|row| row.card == card)
            .unwrap_or_else(|| panic!("a row for {card}"))
    }

    fn counted_as_played(stats: &CardStats) {
        assert_eq!((stats.played.games, stats.played.wins), (1, 1), "{stats:?}");
        assert_eq!(stats.drawn_not_played.games, 0, "{stats:?}");
        assert_eq!(jackioh_engine::wire::not_drawn(stats).games, 0, "{stats:?}");
    }

    #[test]
    fn r4279000_tatches_summoned_from_the_deck_by_a_tribal_play_is_its_seat_s_and_counts_as_played() {
        register_all();
        let mut s = scenario(json!({
            "p1": { "mana": 10, "hand": [VANILLA], "library": [FILLER, TATCHES, FILLER] },
            "p2": { "hand": [VANILLA], "library": [FILLER, FILLER, FILLER, FILLER] },
        }));
        let mut reader = SummaryReader::new(s.state());
        let turn = s.state().turn;
        step(&mut reader, &mut s, |s| {
            s.play(VANILLA, json!({}));
        });
        assert!(
            !s.state().players[P1].library.iter().any(|card| card.def_id == TATCHES),
            "Tatches left the deck"
        );

        let p1 = reader.seat(P1, list(&[VANILLA, FILLER, TATCHES, FILLER]));
        assert_eq!(p1.played, [VANILLA]);
        assert!(p1.drawn.is_empty());
        assert_eq!(p1.cast_or_summoned, Some(vec![cast(TATCHES, turn)]));
        assert_eq!(reader.seat(P2, Vec::new()).cast_or_summoned, None);
        counted_as_played(&figures(p1, TATCHES));
    }

    /// R767000: `run` under Tatches' script kept for v0.6.7k, which also summoned from the hand.
    fn tatches_from_the_hand<T>(run: impl FnOnce() -> T) -> T {
        register_all();
        let (_, _, kept) = jackioh_cards::KEPT_SCRIPTS
            .iter()
            .find(|(id, version, _)| *id == TATCHES && *version == "v0.6.7k")
            .expect("Tatches' v0.6.7k script is kept");
        let shipped: &'static jackioh_engine::ShippedCatalog =
            Box::leak(Box::new(jackioh_engine::ShippedCatalog::new(
                "kept",
                CATALOG.clone(),
                IndexMap::from([(TATCHES.to_string(), kept())]),
            )));
        jackioh_engine::with_shipped(Some(shipped), run)
    }

    #[test]
    fn r4279000_tatches_summoned_from_the_hand_is_its_seat_s_once() {
        tatches_from_the_hand(|| {
            let mut s = scenario(json!({
                "p1": { "mana": 10, "hand": [VANILLA, TATCHES], "library": [FILLER, FILLER] },
                "p2": { "hand": [VANILLA], "library": [FILLER, FILLER, FILLER, FILLER] },
            }));
            let mut reader = SummaryReader::new(s.state());
            let turn = s.state().turn;
            step(&mut reader, &mut s, |s| {
                s.play(VANILLA, json!({}));
            });
            assert!(!s.hand(P1).iter().any(|card| card.def_id == TATCHES));

            let p1 = reader.seat(P1, list(&[VANILLA, TATCHES, FILLER, FILLER]));
            assert_eq!(p1.played, [VANILLA]);
            assert_eq!(p1.cast_or_summoned, Some(vec![cast(TATCHES, turn)]));
            counted_as_played(&figures(p1, TATCHES));
        });
    }

    /// Tommy Tempo and Hinder on top of p1's deck: the draw casts it, never a draw into the hand nor a play (§2.4, R2179002).
    #[test]
    fn r4279000_a_card_cast_on_its_draw_is_its_seat_s_cast_once_and_counts_as_played() {
        register_all();
        for card in [TOMMY, HINDER] {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "hand": [VANILLA], "library": [card, VANILLA, VANILLA, VANILLA, VANILLA] },
                "p2": { "hand": [VANILLA], "library": [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA] },
            }));
            let mut reader = SummaryReader::new(s.state());
            step(&mut reader, &mut s, |s| {
                s.end_turn();
            });
            let Some(turn) = s.events().iter().find_map(|event| match event {
                GameEvent::TurnStarted { player: P1, turn, .. } => Some(*turn),
                _ => None,
            }) else {
                panic!("{card}: p1's turn began");
            };
            assert!(
                s.events().iter().any(|event| matches!(
                    event,
                    GameEvent::CardPlayed { player: P1, def_id, on_draw: Some(true), .. } if def_id == card
                )),
                "{card} was cast on its draw"
            );

            let deck = list(&[card, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA]);
            let p1 = reader.seat(P1, deck);
            assert!(p1.played.is_empty(), "{card}: {:?}", p1.played);
            assert!(!p1.drawn.iter().any(|id| id == card), "{card}: {:?}", p1.drawn);
            assert_eq!(p1.cast_or_summoned, Some(vec![cast(card, turn)]), "{card}");
            counted_as_played(&figures(p1, card));
        }
    }
}

/// R4672000 to R4672002: each play's variant, each Created card's maker and each Discover-like pick.
mod r4672000_choices_and_makers {
    use super::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const FILLER: &str = "core-005"; // Stockpile: a cheap Spell that keeps a library or a hand.
    const ANCHOR: &str = "core-010"; // Rapid Replenish: a cheap Spell.
    const FLOOD: &str = "core-017"; // Flood: Radiant, Choose one of three (declared, R81).
    const POCKET_CHAOS: &str = "core-087"; // Pocket Chaos: Radiant, a swap and a gift choice (declared).
    const TUTOR: &str = "core-051"; // KY's Private Tutor: a type, then a bracket, then a reveal (prompts).
    const DIVIDEND: &str = "core-024"; // Efficiency Dividend: X, and Choose one (declared).
    const PREP: &str = "classic-035"; // Prep: an Embiggen Spell.
    const LAST_HERO: &str = "vainglorious-096-1"; // The Last Hero: Heroic; Radiant, always Mighty.
    const MIGHTY: &str = jackioh_engine::heroic::MIGHTY;
    const MOTHER: &str = "classicplus-012"; // The Mother Pancake: end of turn, a random Pancake token.
    const BLUEPRINTS: &str = "meditative-097"; // Jlockeed's Evil Blueprints: Discover a building.
    const TOKEN_MAKER: &str = "core-015"; // Me and Mr Token: Cry: Summon a Rush Token.
    const RUSH_TOKEN: &str = "core-t-rush";

    fn step(reader: &mut SummaryReader, s: &mut Scenario, verb: impl FnOnce(&mut Scenario)) {
        let before = s.state().clone();
        let from = s.events().len();
        verb(s);
        reader.step(&before, s.last_action(), &s.events()[from..], s.state());
    }

    fn by(card: &str, radiant: bool) -> MadeBy {
        MadeBy { card: card.to_string(), radiant }
    }

    fn modes(options: &[&str]) -> PlayVariant {
        PlayVariant {
            modes: options.iter().map(|option| option.to_string()).collect(),
            ..PlayVariant::default()
        }
    }

    fn no_view_names_modes(s: &Scenario) {
        for seat in [P1, P2] {
            let events = serde_json::to_string(&s.view(seat).events).expect("a view serializes");
            assert!(events.contains("cardPlayed"), "{}'s view", seat.as_str());
            assert!(!events.contains("\"modes\""), "{}'s view: {events}", seat.as_str());
        }
    }

    #[test]
    fn r4672000_a_declared_choose_one_is_the_play_s_variant() {
        register_all();
        let mut s = scenario(json!({
            "p1": { "mana": 10, "hand": [{ "def": FLOOD, "radiant": true }, ANCHOR], "library": [FILLER, FILLER] },
            "p2": { "field": ["core-008"], "hand": [ANCHOR], "library": [FILLER, FILLER] },
        }));
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(FLOOD, json!({ "modes": ["bounce all enemy units"] }));
        });
        assert!(s.events().iter().any(|event| matches!(
            event,
            GameEvent::CardPlayed { def_id, modes: Some(modes), .. }
                if def_id == FLOOD && *modes == ["bounce all enemy units"]
        )));
        no_view_names_modes(&s);
        step(&mut reader, &mut s, |s| {
            s.play(ANCHOR, json!({}));
        });

        let p1 = reader.seat(P1, Vec::new());
        assert_eq!(p1.played, [FLOOD, ANCHOR]);
        assert_eq!(p1.played_radiant, Some(vec![true, false]));
        assert_eq!(p1.played_variants, Some(vec![Some(modes(&["bounce all enemy units"])), None]));
        assert_eq!(reader.seat(P2, Vec::new()).played_variants, None);
    }

    #[test]
    fn r4672000_a_play_with_two_declared_choices_records_both_in_the_card_s_order() {
        register_all();
        let mut s = scenario(json!({
            "p1": { "mana": 10, "health": 12, "hand": [{ "def": POCKET_CHAOS, "radiant": true }, FILLER] },
            "p2": { "hand": [FILLER], "health": 25 },
        }));
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(POCKET_CHAOS, json!({ "modes": ["health", "skip"] }));
        });
        let p1 = reader.seat(P1, Vec::new());
        assert_eq!(p1.played_variants, Some(vec![Some(modes(&["health", "skip"]))]));
    }

    #[test]
    fn r4672000_r4672002_choices_asked_as_the_card_resolves_join_its_variant_and_its_reveal_is_a_pick() {
        register_all();
        let library = [ANCHOR, FILLER, "core-016", ANCHOR, FILLER];
        let mut s = scenario(json!({
            "seed": "r4672000-tutor",
            "p1": { "hand": [TUTOR, ANCHOR], "library": library },
            "p2": { "hand": [ANCHOR], "library": library },
        }));
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(TUTOR, json!({}));
        });
        step(&mut reader, &mut s, |s| {
            s.answer(json!("Spell"));
        });
        step(&mut reader, &mut s, |s| {
            s.answer(json!("0-1"));
        });
        let reveal = s.state().pending.clone().expect("the reveal is open");
        assert_eq!(reveal.kind, PromptKind::Discover);
        let revealed: Vec<(String, String)> = reveal
            .options
            .iter()
            .filter_map(|option| match &option.selection {
                Selection::Instance { instance_id } => {
                    Some((instance_id.clone(), s.card(instance_id).def_id.clone()))
                }
                _ => None,
            })
            .collect();
        let (picked, picked_card) = revealed.first().cloned().expect("a revealed card");
        step(&mut reader, &mut s, |s| {
            s.answer(json!(picked));
        });
        assert!(s.state().pending.is_none());

        let p1 = reader.seat(P1, Vec::new());
        assert_eq!(p1.played, [TUTOR]);
        assert_eq!(p1.played_variants, Some(vec![Some(modes(&["Spell", "0-1"]))]));
        assert_eq!(
            p1.picks,
            Some(vec![CardPick {
                source: by(TUTOR, false),
                offered: revealed.into_iter().map(|(_, card)| card).collect(),
                picked: vec![picked_card],
            }])
        );
        assert_eq!(reader.seat(P2, Vec::new()).picks, None);
    }

    /// The Radiant Tutor's Echo (§6.2) asks again: the variant is the first resolution's, each reveal a pick of its own.
    #[test]
    fn r4672000_r4672002_an_echo_repeat_adds_no_choice_to_the_variant_and_its_reveal_is_another_pick() {
        register_all();
        let library = [ANCHOR, FILLER, "core-016", ANCHOR, FILLER, ANCHOR, FILLER];
        let mut s = scenario(json!({
            "seed": "r4672000-echo",
            "p1": { "hand": [{ "def": TUTOR, "radiant": true }, ANCHOR], "library": library },
            "p2": { "hand": [ANCHOR], "library": library },
        }));
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(TUTOR, json!({}));
        });
        for (kind, bracket) in [("Spell", "0-1"), ("Spell", "0-1")] {
            step(&mut reader, &mut s, |s| {
                s.answer(json!(kind));
            });
            step(&mut reader, &mut s, |s| {
                s.answer(json!(bracket));
            });
            let reveal = s.state().pending.clone().expect("the reveal is open");
            let picked = match reveal.options.first().map(|option| &option.selection) {
                Some(Selection::Instance { instance_id }) => instance_id.clone(),
                other => panic!("a revealed instance, not {other:?}"),
            };
            step(&mut reader, &mut s, |s| {
                s.answer(json!(picked));
            });
        }
        assert!(s.state().pending.is_none());

        let p1 = reader.seat(P1, Vec::new());
        assert_eq!(p1.played_radiant, Some(vec![true]));
        assert_eq!(p1.played_variants, Some(vec![Some(modes(&["Spell", "0-1"]))]));
        let picks = p1.picks.unwrap_or_default();
        assert_eq!(picks.len(), 2, "{picks:?}");
        assert!(picks.iter().all(|pick| pick.source == by(TUTOR, true) && pick.picked.len() == 1));
    }

    #[test]
    fn r4672000_an_x_card_records_each_x_it_was_paid_at() {
        register_all();
        for x in [1, 2] {
            let mut s = scenario(json!({
                "p1": { "mana": 10, "hand": [DIVIDEND, ANCHOR], "library": [FILLER, FILLER] },
                "p2": { "hand": [ANCHOR], "library": [FILLER, FILLER] },
            }));
            let mut reader = SummaryReader::new(s.state());
            step(&mut reader, &mut s, |s| {
                s.play(DIVIDEND, json!({ "x": x, "modes": ["mana"] }));
            });
            let p1 = reader.seat(P1, Vec::new());
            assert_eq!(
                p1.played_variants,
                Some(vec![Some(PlayVariant { x: Some(x), ..modes(&["mana"]) })]),
                "X={x}"
            );
        }
    }

    #[test]
    fn r4672000_an_embiggen_card_records_whether_it_was_embiggened() {
        register_all();
        for embiggened in [false, true] {
            let mut s = scenario(json!({
                "p1": { "mana": 10, "hand": [PREP, ANCHOR], "library": [ANCHOR, FILLER] },
                "p2": { "hand": [ANCHOR], "library": [FILLER, FILLER] },
            }));
            let mut reader = SummaryReader::new(s.state());
            step(&mut reader, &mut s, |s| {
                s.play(PREP, if embiggened { json!({ "embiggen": true }) } else { json!({}) });
            });
            let p1 = reader.seat(P1, Vec::new());
            assert_eq!(
                p1.played_variants,
                Some(vec![Some(PlayVariant { embiggened: Some(embiggened), ..PlayVariant::default() })]),
                "embiggened: {embiggened}"
            );
        }
    }

    #[test]
    fn r8856002_a_heroic_card_played_mighty_records_its_option_and_no_embiggen() {
        register_all();
        let mut s = scenario(json!({
            "p1": { "mana": 10, "hand": [{ "defId": LAST_HERO, "radiant": true }], "library": [ANCHOR, FILLER] },
            "p2": { "hand": [ANCHOR], "library": [FILLER, FILLER] },
        }));
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(LAST_HERO, json!({ "embiggen": true, "modes": [MIGHTY] }));
        });
        assert_eq!(reader.seat(P1, Vec::new()).played_variants, Some(vec![Some(modes(&[MIGHTY]))]));
    }

    #[test]
    fn r4672001_a_random_output_names_its_source() {
        register_all();
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [FILLER], "field": [{ "def": MOTHER, "radiant": radiant }], "library": [FILLER, FILLER] },
                "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
            }));
            let mut reader = SummaryReader::new(s.state());
            step(&mut reader, &mut s, |s| {
                s.end_turn();
            });
            let p1 = reader.seat(P1, Vec::new());
            let made = p1.created_unused.clone().unwrap_or_default();
            assert!(!made.is_empty(), "Radiant {radiant}: a Pancake was made");
            assert!(made.iter().all(|card| card.starts_with("classicplus-012-")), "{made:?}");
            assert_eq!(
                p1.created_unused_sources,
                Some(vec![Some(by(MOTHER, radiant)); made.len()]),
                "Radiant {radiant}"
            );
        }
    }

    #[test]
    fn r4672001_r4672002_a_discover_names_its_source_and_its_offer() {
        register_all();
        let mut s = scenario(json!({
            "seed": "r4672001-blueprints",
            "p1": { "hand": [BLUEPRINTS, ANCHOR], "library": [FILLER, FILLER] },
            "p2": { "hand": [ANCHOR], "library": [FILLER, FILLER] },
        }));
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(BLUEPRINTS, json!({}));
        });
        let offered = s.prompt_modes();
        assert_eq!(offered.len(), 3);
        let picked = offered[1].clone();
        step(&mut reader, &mut s, |s| {
            s.answer(json!(picked));
        });

        let p1 = reader.seat(P1, Vec::new());
        assert_eq!(p1.played, [BLUEPRINTS]);
        assert_eq!(p1.created_unused, Some(vec![picked.clone()]));
        assert_eq!(p1.created_unused_sources, Some(vec![Some(by(BLUEPRINTS, false))]));
        assert_eq!(
            p1.picks,
            Some(vec![CardPick { source: by(BLUEPRINTS, false), offered, picked: vec![picked] }])
        );
    }

    #[test]
    fn r4672001_a_summoned_token_names_its_source() {
        register_all();
        let mut s = scenario(json!({ "p1": { "hand": [TOKEN_MAKER] } }));
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(TOKEN_MAKER, json!({}));
        });
        let p1 = reader.seat(P1, Vec::new());
        let used = p1.created_used.clone().unwrap_or_default();
        assert_eq!(used.len(), 1);
        assert_eq!(used[0].card, RUSH_TOKEN);
        assert_eq!(used[0].source, Some(by(TOKEN_MAKER, false)));

        assert!(!s.state().makers.is_empty());
        let mut without = s.state().clone();
        without.makers.clear();
        assert_eq!(hash_state(&without), hash_state(s.state()));
    }

    #[test]
    fn r4672001_the_coin_names_no_source() {
        let summary = super::r2089000_created_cards::coin_game();
        let p2 = &summary.seats.p2;
        assert_eq!(p2.created_unused, Some(vec![COIN_DEF_ID.to_string()]));
        assert_eq!(p2.created_unused_sources, None);
    }
}

/// R8748000: the card each Created card's viewers are told made it, on real cards.
mod r8748000_makers_told {
    use super::*;
    use jackioh_engine::testkit::PlayerId::{P1, P2};

    const MOTHER_PANCAKE: &str = "classicplus-012";
    const FILLER: &str = "core-005";

    fn created_in(hand: &HandView) -> Vec<CardView> {
        let HandView::Cards(hand) = hand else { panic!("the holder's hand is cards") };
        hand.iter().filter(|card| card.created == Some(true)).cloned().collect()
    }

    #[test]
    fn r8748000_mother_pancakes_tokens_name_her() {
        register_all();
        let mut s = scenario(json!({
            "seed": "r8748000",
            "p1": { "field": [MOTHER_PANCAKE], "hand": [FILLER], "library": [FILLER, FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER] },
        }));
        s.end_turn();
        let made = created_in(&s.view(P1).you.hand);
        assert!(!made.is_empty(), "she makes Pancakes at the end of her turn");
        for card in made {
            assert_eq!(card.maker.as_deref(), Some(MOTHER_PANCAKE), "{}", card.def_id);
        }
    }

    #[test]
    fn r8748000_the_coin_has_no_maker() {
        let (state, _, _) = super::r2089000_created_cards::coin_start("created-coin");
        let made = created_in(&view_for(&state, P2).you.hand);
        assert_eq!(made.len(), 1);
        assert_eq!((made[0].def_id.as_str(), &made[0].maker), (COIN_DEF_ID, &None));
    }
}

/// R4672000: which of a card's own `mode` prompts join its play's variant: its player's, never its opponent's.
mod r4672000_whose_choice {
    use super::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const FILLER: &str = "core-005"; // Stockpile: a cheap Spell that keeps a library or a hand.
    const TRIAL: &str = "core-082"; // KY's Trial: Discover one of 3 random sets, then a number in it.
    const PICKLE: &str = "classic-008"; // Pickle: the opponent chooses, three times.
    const MY_DECK: [&str; 4] = ["core-019", "core-025", "core-012", "core-020"];
    const THEIR_DECK: [&str; 4] = ["core-006", "core-035", "core-048", "core-039"];

    fn step(reader: &mut SummaryReader, s: &mut Scenario, verb: impl FnOnce(&mut Scenario)) {
        let before = s.state().clone();
        let from = s.events().len();
        verb(s);
        reader.step(&before, s.last_action(), &s.events()[from..], s.state());
    }

    fn no_modes_recorded(reader: &SummaryReader) {
        for seat in [P1, P2] {
            let summary =
                serde_json::to_string(&reader.seat(seat, Vec::new())).expect("a summary serializes");
            assert!(!summary.contains("\"modes\""), "{}'s record: {summary}", seat.as_str());
        }
    }

    /// KY's Trial's first prompt offers a set at random, a `mode` prompt its player answers: the set is the variant (R4672002).
    #[test]
    fn r4672000_a_random_offer_its_player_answers_is_the_play_s_variant_and_no_pick() {
        register_all();
        let mut s = scenario(json!({
            "seed": "r4672000-trial",
            "p1": { "hand": [TRIAL, FILLER], "library": [FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
        }));
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(TRIAL, json!({}));
        });
        let pending = s.state().pending.clone().expect("the set prompt is open");
        assert_eq!(pending.kind, PromptKind::Mode);
        let sets = s.prompt_modes();
        assert_eq!(sets.len(), 3);
        let set = sets[0].clone();
        step(&mut reader, &mut s, |s| {
            s.answer(json!(set));
        });
        let number = s.prompt_modes().first().cloned().expect("the number Discover is open");
        step(&mut reader, &mut s, |s| {
            s.answer(json!(number));
        });
        assert!(s.state().pending.is_none());

        let p1 = reader.seat(P1, Vec::new());
        assert_eq!(p1.played, [TRIAL]);
        assert_eq!(
            p1.played_variants,
            Some(vec![Some(PlayVariant { modes: vec![set], ..PlayVariant::default() })])
        );
        assert_eq!(p1.picks, None);
    }

    /// Pickle's questions wait for the opponent's next turn (R1279000): no part of the variant.
    #[test]
    fn r4672000_pickle_s_questions_asked_on_the_opponent_s_turn_are_no_part_of_its_variant() {
        register_all();
        let mut s = scenario(json!({
            "p1": { "hand": [PICKLE, FILLER], "library": MY_DECK.to_vec() },
            "p2": { "hand": ["core-008", "core-011", "core-015"], "library": THEIR_DECK.to_vec() },
        }));
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(PICKLE, json!({}));
        });
        step(&mut reader, &mut s, |s| {
            s.end_turn();
        });
        for answer in ["exile", "discard", "draw"] {
            assert_eq!(s.state().pending.as_ref().map(|pending| pending.player_id), Some(P2));
            step(&mut reader, &mut s, |s| {
                s.answer(json!(answer));
            });
        }
        assert!(s.state().pending.is_none());
        assert_eq!(reader.seat(P1, Vec::new()).played, [PICKLE]);
        no_modes_recorded(&reader);
    }

    /// On v0.4.0's kept script (R767000) p2's answers, drawn in the play (R5710000), are no part of the variant.
    #[test]
    fn r4672000_r5710000_pickle_s_questions_its_opponent_answers_while_it_resolves_are_no_part_of_its_variant()
     {
        register_all();
        let shipped = jackioh_cards::shipped_catalog("v0.4.0").expect("v0.4.0 is carried");
        jackioh_engine::with_shipped(Some(shipped), || {
            let mut s = scenario(json!({
                "p1": { "hand": [PICKLE, FILLER], "library": MY_DECK.to_vec() },
                "p2": { "hand": ["core-008", "core-011", "core-015"], "library": THEIR_DECK.to_vec() },
            }));
            let mut reader = SummaryReader::new(s.state());
            step(&mut reader, &mut s, |s| {
                s.play(PICKLE, json!({}));
            });
            assert_eq!(s.state().active, P1);
            assert!(s.state().pending.is_none());
            assert!(
                s.last_events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::PromptAnswered { player: P2, .. })),
                "p2's questions were drawn in the play"
            );
            assert_eq!(reader.seat(P1, Vec::new()).played, [PICKLE]);
            no_modes_recorded(&reader);
        });
    }
}

/// R4707000: what each play rolled, pinned by `rngCursor` as `c095_call_to_chaos.rs` pins it: Call to Chaos's entries by place in its table, a pick-N list's, coins' heads with and without Lucky, a Trap's coin, Dice of Doom by its 67.
mod r4707000_rolled_outcomes {
    use super::*;
    use jackioh_engine::subsystems::{CHAOS_EFFECTS, ChaosEffectDef, roll_chaos_effects};

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const SEED: &str = "r4707000-rolled";
    const CURSOR_SEARCH: u32 = 2000;
    const FILLER: &str = "core-005"; // Stockpile: a cheap Spell that keeps a library or a hand.
    const CHAOS: &str = "core-095"; // Call to Chaos (Core Edition): one of ten effects, three Radiant.
    const PRIME: &str = "meditative-049-1"; // YileGPT Prime: Cry, do 2 of 5 at random (Radiant: all 5).
    const MID_LOSER: &str = "classicplus-019-3"; // Mid Loser: Cry: flip a coin (Radiant: Lucky 1).
    const GARY: &str = "core-004"; // Gary the Gambler: Cry, flip 6 coins.
    const ACE: &str = "classic-065"; // Ace in the Hole: a Trap, end of turn flip a coin.
    const DOOM: &str = "stinkyscape-154"; // Dice of Doom: a d100, a hit on 67.
    const DOOM_HIT: i32 = 67;
    const DOOM_SIDES: i32 = 100;

    fn step(reader: &mut SummaryReader, s: &mut Scenario, verb: impl FnOnce(&mut Scenario)) {
        let before = s.state().clone();
        let from = s.events().len();
        verb(s);
        reader.step(&before, s.last_action(), &s.events()[from..], s.state());
    }

    fn holding(card: &str, radiant: bool, cursor: u32) -> Scenario {
        register_all();
        let mut s = scenario(json!({
            "seed": SEED,
            "p1": {
                "mana": 10,
                "hand": [{ "def": card, "radiant": radiant }, FILLER],
                "library": [FILLER, FILLER, FILLER, FILLER],
            },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER, FILLER] },
        }));
        s.state_mut().rng_cursor = cursor;
        s
    }

    fn played(card: &str, radiant: bool, cursor: u32, unit: bool) -> (Scenario, SummaryReader) {
        let mut s = holding(card, radiant, cursor);
        let mut reader = SummaryReader::new(s.state());
        let declared = if unit { json!({ "zone": 1 }) } else { json!({}) };
        step(&mut reader, &mut s, |s| {
            s.play(card, declared);
        });
        (s, reader)
    }

    fn rolled_by(reader: &SummaryReader, player: PlayerId) -> Vec<Vec<RolledOutcome>> {
        reader
            .seat(player, Vec::new())
            .played_variants
            .unwrap_or_default()
            .into_iter()
            .map(|variant| variant.map(|variant| variant.rolled).unwrap_or_default())
            .collect()
    }

    fn chaos_roll(radiant: bool, cursor: u32) -> Vec<ChaosEffectDef> {
        roll_chaos_effects(&mut Rng::new(SEED, cursor), radiant, None)
    }

    fn chaos_outcome(rolled: &[ChaosEffectDef]) -> RolledOutcome {
        RolledOutcome::Effect {
            card: CHAOS.to_string(),
            picked: rolled
                .iter()
                .filter_map(|entry| CHAOS_EFFECTS.iter().position(|one| one.name == entry.name))
                .map(|at| i32::try_from(at).unwrap_or(i32::MAX))
                .collect(),
            labels: rolled.iter().map(|entry| entry.label.to_string()).collect(),
            of: i32::try_from(CHAOS_EFFECTS.len()).unwrap_or(i32::MAX),
        }
    }

    fn chaos_events(s: &Scenario) -> Vec<&GameEvent> {
        s.events().iter().filter(|event| matches!(event, GameEvent::ChaosRolled { .. })).collect()
    }

    fn no_view_names_the_record_s_fields(s: &Scenario) {
        for seat in [P1, P2] {
            let events = serde_json::to_string(&s.view(seat).events).expect("a view serializes");
            for field in ["\"indices\"", "\"tableSize\"", "\"hit\""] {
                assert!(!events.contains(field), "{}'s view names {field}: {events}", seat.as_str());
            }
        }
    }

    #[test]
    fn r4707000_a_core_call_to_chaos_records_the_one_effect_it_rolled() {
        let cursor = (0..CURSOR_SEARCH)
            .find(|cursor| chaos_roll(false, *cursor).iter().map(|entry| entry.name).eq(["heal"]))
            .expect("a cursor whose base roll is the heal");
        let (s, reader) = played(CHAOS, false, cursor, false);
        let rolled = chaos_roll(false, cursor);
        assert_eq!(rolled_by(&reader, P1), [vec![chaos_outcome(&rolled)]]);
        assert_eq!(
            chaos_outcome(&rolled),
            RolledOutcome::Effect {
                card: CHAOS.to_string(),
                picked: vec![1],
                labels: vec!["Heal your hero 35".to_string()],
                of: 10,
            }
        );
        let [GameEvent::ChaosRolled { indices, table_size, .. }] = chaos_events(&s)[..] else {
            panic!("one chaosRolled: {:?}", chaos_events(&s));
        };
        assert_eq!((indices.clone(), *table_size), (Some(vec![1]), Some(10)));
        no_view_names_the_record_s_fields(&s);
        assert_eq!(reader.seat(P1, Vec::new()).played, [CHAOS]);
        assert_eq!(reader.seat(P2, Vec::new()).played_variants, None);
    }

    #[test]
    fn r4707000_a_radiant_call_to_chaos_records_its_three() {
        let cursor = (0..CURSOR_SEARCH)
            .find(|cursor| {
                let rolled = chaos_roll(true, *cursor);
                rolled.len() == 3 && rolled.iter().all(|entry| entry.name != "recast")
            })
            .expect("a cursor whose Radiant roll leaves out the recursion");
        let (s, reader) = played(CHAOS, true, cursor, false);
        let rolled = chaos_roll(true, cursor);
        let outcome = chaos_outcome(&rolled);
        let RolledOutcome::Effect { picked, .. } = &outcome else {
            unreachable!("a table's roll");
        };
        assert_eq!(picked.len(), 3);
        assert!(picked.windows(2).all(|pair| pair[0] < pair[1]), "in the table's order: {picked:?}");
        assert_eq!(rolled_by(&reader, P1), [vec![outcome]]);
        assert_eq!(reader.seat(P1, Vec::new()).played_radiant, Some(vec![true]));
        no_view_names_the_record_s_fields(&s);
    }

    #[test]
    fn r4707000_a_recursion_credits_the_chain_s_rolls_to_the_play_that_began_it() {
        let (s, reader) = (0..CURSOR_SEARCH)
            .filter(|cursor| chaos_roll(false, *cursor).iter().map(|entry| entry.name).eq(["recast"]))
            .map(|cursor| played(CHAOS, false, cursor, false))
            .find(|(s, _)| chaos_events(s).len() == 2 && s.state().pending.is_none())
            .expect("a cursor whose recursion casts an edition that rolls once and asks nothing");
        let events = chaos_events(&s);
        let GameEvent::ChaosRolled {
            def_id: cast,
            effects,
            indices: Some(indices),
            table_size: Some(size),
            ..
        } = events[1]
        else {
            panic!("the cast's roll names its places: {:?}", events[1]);
        };
        let recast = RolledOutcome::Effect {
            card: CHAOS.to_string(),
            picked: vec![9],
            labels: vec!["Cast a random Call to Chaos".to_string()],
            of: 10,
        };
        let its_own = RolledOutcome::Effect {
            card: cast.clone(),
            picked: indices.clone(),
            labels: effects.clone(),
            of: *size,
        };
        assert_eq!(rolled_by(&reader, P1), [vec![recast, its_own]]);
        let p1 = reader.seat(P1, Vec::new());
        let used = p1.created_used.expect("the cast is a used Created card");
        assert!(used.iter().any(|one| one.card == *cast), "{used:?}");
        assert!(
            used.iter().all(|one| one.variant.as_ref().is_none_or(|variant| variant.rolled.is_empty())),
            "{used:?}"
        );
    }

    #[test]
    fn r4707000_a_pick_n_list_records_the_entries_it_drew() {
        let cursor = 0;
        let (s, reader) = played(PRIME, false, cursor, true);
        let mut rng = Rng::new(SEED, cursor);
        let mut left: Vec<i32> = (0..5).collect();
        let mut picked: Vec<i32> = (0..2).map(|_| left.remove(rng.int(left.len() as i32) as usize)).collect();
        picked.sort();
        let [GameEvent::ChaosRolled { effects, .. }] = chaos_events(&s)[..] else {
            panic!("one announcement: {:?}", chaos_events(&s));
        };
        assert_eq!(
            rolled_by(&reader, P1),
            [vec![RolledOutcome::Effect { card: PRIME.to_string(), picked, labels: effects.clone(), of: 5 }]]
        );
        let (s, reader) = played(PRIME, true, cursor, true);
        assert!(
            chaos_events(&s)
                .iter()
                .all(|event| matches!(event, GameEvent::ChaosRolled { indices: None, table_size: None, .. })),
            "{:?}",
            chaos_events(&s)
        );
        assert_eq!(reader.seat(P1, Vec::new()).played, [PRIME]);
        assert_eq!(reader.seat(P1, Vec::new()).played_variants, None);
    }

    #[test]
    fn r4707000_a_coin_records_its_heads_with_and_without_lucky() {
        for (radiant, lucky) in [(false, 0), (true, 1)] {
            for cursor in [0, 1, 2, 3] {
                let mut rng = Rng::new(SEED, cursor);
                let heads = (0..=lucky).fold(false, |any, _| rng.coin() || any);
                let (_, reader) = played(MID_LOSER, radiant, cursor, true);
                assert_eq!(
                    rolled_by(&reader, P1),
                    [vec![RolledOutcome::Coin {
                        card: MID_LOSER.to_string(),
                        coins: 1,
                        heads: i32::from(heads),
                        lucky,
                    }]],
                    "radiant {radiant}, cursor {cursor}"
                );
            }
        }
        let cursor = 7;
        let mut rng = Rng::new(SEED, cursor);
        let heads = (0..6).filter(|_| rng.coin()).count();
        let (_, reader) = played(GARY, false, cursor, true);
        assert_eq!(
            rolled_by(&reader, P1),
            [vec![RolledOutcome::Coin {
                card: GARY.to_string(),
                coins: 6,
                heads: i32::try_from(heads).unwrap_or(i32::MAX),
                lucky: 0,
            }]]
        );
    }

    #[test]
    fn r4707000_a_trap_s_coin_joins_the_play_that_set_it() {
        let mut s = holding(ACE, false, 0);
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(ACE, json!({}));
        });
        assert_eq!(reader.seat(P1, Vec::new()).played, [ACE]);
        assert_eq!(reader.seat(P1, Vec::new()).played_variants, None);
        let mut rng = Rng::new(SEED, s.state().rng_cursor);
        let heads = rng.coin();
        step(&mut reader, &mut s, |s| {
            s.end_turn();
        });
        assert_eq!(
            rolled_by(&reader, P1),
            [vec![RolledOutcome::Coin {
                card: ACE.to_string(),
                coins: 1,
                heads: i32::from(heads),
                lucky: 0,
            }]]
        );
    }

    #[test]
    fn r4707000_dice_of_doom_records_67_and_not_67() {
        let face_at = |cursor: u32| Rng::new(SEED, cursor).int(DOOM_SIDES) + 1;
        let hit = (0..CURSOR_SEARCH)
            .find(|cursor| face_at(*cursor) == DOOM_HIT)
            .expect("a cursor whose d100 lands on 67");
        let miss = (0..CURSOR_SEARCH)
            .find(|cursor| face_at(*cursor) != DOOM_HIT)
            .expect("a cursor whose d100 misses");
        for (cursor, landed) in [(hit, true), (miss, false)] {
            let (s, reader) = played(DOOM, false, cursor, false);
            let roll = RolledOutcome::Die {
                card: DOOM.to_string(),
                sides: DOOM_SIDES,
                lucky: 0,
                hit: Some(RollHit { from: DOOM_HIT, to: DOOM_HIT }),
                kept: vec![face_at(cursor)],
            };
            assert_eq!(roll.came_up(), [if landed { ROLLED_HIT_KEY } else { ROLLED_MISS_KEY }]);
            assert_eq!(rolled_by(&reader, P1), [vec![roll]], "cursor {cursor}");
            no_view_names_the_record_s_fields(&s);
        }
    }
}

/// R8850000 to R8850002: a play's crits, the rolls of a card an effect summoned, and the rolls no play keeps.
mod r8850000_whose_rolls {
    use super::*;
    use jackioh_engine::config::ROLL_EXPECTED_SCALE;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;
    const FILLER: &str = "core-005"; // Stockpile: the rest of a hand or library.
    const ALEX: &str = "vainglorious-068"; // Angry Alex: Rush, Crit 50 (Radiant: Crit 100).
    const LEAGUE: &str = "classicplus-019"; // League of Losers: summons Mid Loser, triggers its Cry's coin.
    const MID_LOSER: &str = "classicplus-019-3";
    const ECHO: &str = "classic-057"; // Echo: the last Spell's text.
    const PLAGUE: &str = "classic-070"; // Book of Plague: Choose one.
    const GARY: &str = "core-004"; // Gary the Gambler: Cry, flip 6 coins.

    fn step(reader: &mut SummaryReader, s: &mut Scenario, verb: impl FnOnce(&mut Scenario)) {
        let before = s.state().clone();
        let from = s.events().len();
        verb(s);
        reader.step(&before, s.last_action(), &s.events()[from..], s.state());
    }

    fn holding(hand: Value) -> (Scenario, SummaryReader) {
        register_all();
        let s = scenario(json!({
            "p1": { "mana": 10, "hand": hand, "library": [FILLER, FILLER, FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER, FILLER] },
        }));
        let reader = SummaryReader::new(s.state());
        (s, reader)
    }

    /// Both seats end a turn: a Unit with Rush reaches the hero from the next one.
    fn round(reader: &mut SummaryReader, s: &mut Scenario) {
        for _ in 0..2 {
            step(reader, s, |s| {
                s.end_turn();
            });
        }
    }

    fn rolled(variants: impl IntoIterator<Item = Option<PlayVariant>>) -> Vec<RolledOutcome> {
        variants.into_iter().flatten().flat_map(|variant| variant.rolled).collect()
    }

    fn played_rolls(reader: &SummaryReader, player: PlayerId) -> Vec<RolledOutcome> {
        rolled(reader.seat(player, Vec::new()).played_variants.unwrap_or_default())
    }

    #[test]
    fn r8850000_a_unit_s_crit_rolls_join_its_play_at_their_odds() {
        let (mut s, mut reader) = holding(json!([ALEX, FILLER]));
        step(&mut reader, &mut s, |s| {
            s.play(ALEX, json!({ "zone": 1 }));
        });
        assert_eq!(played_rolls(&reader, P1), []);
        round(&mut reader, &mut s);
        step(&mut reader, &mut s, |s| {
            s.attack(ALEX, "hero");
        });
        let crit = s
            .events()
            .iter()
            .find_map(|event| match event {
                GameEvent::CritRolled { crit, odds, .. } => Some((*crit, *odds)),
                _ => None,
            })
            .expect("a crit roll");
        assert_eq!(crit.1, Some(500_000), "Crit 50 is one in two");
        let roll =
            |rolls, crits, expected| RolledOutcome::Crit { card: ALEX.to_string(), rolls, crits, expected };
        assert_eq!(played_rolls(&reader, P1), [roll(1, i32::from(crit.0), ROLL_EXPECTED_SCALE / 2)]);
        for seat in [P1, P2] {
            let events = serde_json::to_string(&s.view(seat).events).expect("a view serializes");
            assert!(events.contains("critRolled") && !events.contains("\"odds\""), "{events}");
        }
        // Its next hit joins the same entry; a miss made it sure (R5865001).
        round(&mut reader, &mut s);
        step(&mut reader, &mut s, |s| {
            s.attack(ALEX, "hero");
        });
        let [RolledOutcome::Crit { rolls, crits, expected, .. }] = &played_rolls(&reader, P1)[..] else {
            panic!("one entry: {:?}", played_rolls(&reader, P1));
        };
        let second = if crit.0 { ROLL_EXPECTED_SCALE / 2 } else { ROLL_EXPECTED_SCALE };
        assert_eq!((*rolls, *expected), (2, ROLL_EXPECTED_SCALE / 2 + second));
        assert!(crit.0 || *crits == 1);
    }

    #[test]
    fn r8850000_a_crit_x_that_cannot_miss_is_no_outcome() {
        let (mut s, mut reader) = holding(json!([{ "def": ALEX, "radiant": true }, FILLER]));
        step(&mut reader, &mut s, |s| {
            s.play(ALEX, json!({ "zone": 1 }));
        });
        round(&mut reader, &mut s);
        step(&mut reader, &mut s, |s| {
            s.attack(ALEX, "hero");
        });
        assert_eq!(s.count("critRolled"), 1);
        assert_eq!(played_rolls(&reader, P1), []);
    }

    #[test]
    fn r8850001_a_card_an_effect_summons_keeps_what_it_rolled() {
        let (mut s, mut reader) = holding(json!([LEAGUE, FILLER]));
        step(&mut reader, &mut s, |s| {
            s.play(LEAGUE, json!({}));
        });
        let used = reader.seat(P1, Vec::new()).created_used.expect("the Losers");
        let mid = used.iter().find(|one| one.card == MID_LOSER).expect("Mid Loser");
        let coins = rolled([mid.variant.clone()]);
        assert!(
            matches!(&coins[..], [RolledOutcome::Coin { card, coins: 1, .. }] if card == MID_LOSER),
            "{coins:?}"
        );
        assert_eq!(played_rolls(&reader, P1), []);
    }

    #[test]
    fn r8850001_echo_keeps_no_choice_or_roll_of_the_spell_it_copies() {
        let (mut s, mut reader) = holding(json!([PLAGUE, ECHO, FILLER]));
        let option = legal_actions(s.state(), P1)
            .iter()
            .map(|action| serde_json::to_value(action).expect("an action serializes"))
            .find_map(|action| action["modes"].as_array().and_then(|modes| modes.first().cloned()))
            .expect("Book of Plague's first option");
        step(&mut reader, &mut s, |s| {
            s.play(PLAGUE, json!({ "modes": [option] }));
        });
        step(&mut reader, &mut s, |s| {
            s.play(ECHO, json!({ "modes": [option] }));
        });
        let seat = reader.seat(P1, Vec::new());
        assert_eq!(seat.played, [PLAGUE, ECHO]);
        let variants = seat.played_variants.expect("the Book's choice");
        assert_eq!(variants[0].as_ref().map(|variant| variant.modes.len()), Some(1));
        assert_eq!(variants[1], None);
    }

    #[test]
    fn r8850001_a_roll_joins_only_its_own_seat_s_play_of_its_own_card() {
        let (mut s, mut reader) = holding(json!([GARY, FILLER]));
        step(&mut reader, &mut s, |s| {
            s.play(GARY, json!({ "zone": 1 }));
        });
        let own = played_rolls(&reader, P1);
        assert_eq!(own.len(), 1);
        let gary = s.card(GARY).id.clone();
        let roll = |player: PlayerId, def_id: &str| GameEvent::Rolled {
            player,
            instance_id: gary.clone(),
            def_id: def_id.to_string(),
            kind: RollKind::Coin,
            sides: 2,
            rolls: vec![RollResult { faces: vec![1], kept: 0 }],
            face_down: None,
            hit: None,
            worst_kept: None,
        };
        let state = s.state().clone();
        // The other seat's, as after a steal, and a card fused into it.
        for event in [roll(P2, GARY), roll(P1, "t-9:core-004+core-095")] {
            reader.step(&state, None, &[event], &state);
        }
        assert_eq!(played_rolls(&reader, P1), own);
        reader.step(&state, None, &[roll(P1, GARY)], &state);
        assert_eq!(played_rolls(&reader, P1).len(), 2);
    }

    #[test]
    fn r8850002_a_roll_that_kept_its_worst_is_recorded_below_zero() {
        let (mut s, mut reader) = holding(json!([GARY, FILLER]));
        step(&mut reader, &mut s, |s| {
            s.play(GARY, json!({ "zone": 1 }));
        });
        let event = GameEvent::Rolled {
            player: P1,
            instance_id: s.card(GARY).id.clone(),
            def_id: GARY.to_string(),
            kind: RollKind::Coin,
            sides: 2,
            rolls: vec![RollResult { faces: vec![1, 0], kept: 1 }],
            face_down: None,
            hit: None,
            worst_kept: Some(true),
        };
        let state = s.state().clone();
        reader.step(&state, None, &[event], &state);
        assert!(
            matches!(played_rolls(&reader, P1).last(), Some(RolledOutcome::Coin { lucky: -1, .. })),
            "{:?}",
            played_rolls(&reader, P1)
        );
    }
}

// R5696000: a card a granted ability makes is credited to the card that granted it, on the grant's face, never
// to the Unit wearing it; the wearer's own Death keeps its own credit.
mod r5696000_granted_makers {
    use super::*;
    use jackioh_engine::prelude::*;
    use jackioh_engine::testkit::PlayerId::P1;

    const HAT: &str = "felinorsvshumans-021";
    const HAT_DEATH: &str = "felinorsvshumans-021#hatDeath";
    const UNDERCLASSMAN: &str = "meditative-058";
    const BOOK_DEATH: &str = "meditative-058#bookDeath";
    const UPPERCLASSMAN: &str = "meditative-059";
    const FUSED_BOOK_DEATH: &str = "meditative-059#fusedBookDeath";
    const BOOK_WORM: &str = "classicplus-039"; // Book Worm: its own Death adds a Book per Plague token.
    const FILLER: &str = "core-005";

    fn by(card: &str, radiant: bool) -> MadeBy {
        MadeBy { card: card.to_string(), radiant }
    }

    fn made_by(maker: &MakerRecord) -> MadeBy {
        by(&maker.card, maker.radiant)
    }

    fn run(s: &mut Scenario, effects: &[Effect]) {
        let mut events = Vec::new();
        let (seed, cursor) = (s.state().seed.clone(), s.state().rng_cursor);
        let mut rng = Rng::new(&seed, cursor);
        {
            let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
            let mut ctx =
                make_context(&mut sink, None, HookOptions { controller: Some(P1), ..HookOptions::default() });
            apply_effects(effects, &mut ctx);
        }
        s.state_mut().rng_cursor = rng.cursor();
    }

    fn kill(s: &mut Scenario, id: &str) {
        s.card_mut(id).marked_destroyed = Some(true);
        let mut events = Vec::new();
        let (seed, cursor) = (s.state().seed.clone(), s.state().rng_cursor);
        let mut rng = Rng::new(&seed, cursor);
        {
            let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
            state_check(&mut sink);
        }
        s.state_mut().rng_cursor = rng.cursor();
    }

    /// A Book Worm with two Plague tokens wears `grants` and dies: each card it added to p1's hand, with the
    /// maker the game record names for it.
    fn wearer_dies(grants: &[(&str, bool)]) -> Vec<(String, Option<MadeBy>)> {
        register_all();
        let mut s = scenario(json!({
            "seed": "r5696000",
            "p1": {
                "hand": [FILLER],
                "field": [{ "def": BOOK_WORM, "counters": { "plague": 2 } }],
                "library": [FILLER, FILLER, FILLER],
            },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
        }));
        let worm = s.unit_at(P1, 1).id;
        let before: Vec<String> = s.hand(P1).into_iter().map(|card| card.id).collect();
        for (grant, radiant) in grants {
            run(
                &mut s,
                &[grant_ability(json_as(json!({
                    "instanceId": worm,
                    "grant": grant,
                    "radiant": radiant,
                    "params": { "books": 1 },
                })))],
            );
        }
        kill(&mut s, &worm);
        s.expect_in_zone(&worm, "graveyard");
        s.hand(P1)
            .into_iter()
            .filter(|card| !before.contains(&card.id))
            .map(|card| (card.def_id.clone(), s.state().makers.get(&card.id).map(made_by)))
            .collect()
    }

    /// R8748000: the wearer is public, and with it the granter's text, so both seats are told the granter.
    #[test]
    fn r8748000_a_granted_abilitys_card_names_the_granter_to_the_wearers_readers() {
        register_all();
        let mut s = scenario(json!({
            "seed": "r8748000-grant",
            "p1": { "hand": [FILLER], "field": ["stand-in (2) 2/2"], "library": [FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
        }));
        let wearer = s.unit_at(P1, 1).id;
        run(&mut s, &[grant_ability(json_as(json!({ "instanceId": wearer, "grant": HAT_DEATH })))]);
        kill(&mut s, &wearer);
        let hat = s.hand(P1).into_iter().find(|card| card.def_id == HAT).expect("the Top Hat");
        let maker = s.state().makers.get(&hat.id).expect("its maker");
        assert_eq!((maker.card.as_str(), maker.readers.as_slice()), (HAT, PLAYER_IDS.as_slice()));
    }

    fn credited(made: &[(String, Option<MadeBy>)], maker: &MadeBy) -> usize {
        made.iter().filter(|(_, by)| by.as_ref() == Some(maker)).count()
    }

    #[test]
    fn r5696000_a_top_hat_a_granted_death_adds_is_the_hats_on_its_face_and_the_wearers_own_books_stay_its() {
        for radiant in [false, true] {
            let made = wearer_dies(&[(HAT_DEATH, radiant)]);
            let hats: Vec<&Option<MadeBy>> =
                made.iter().filter(|(card, _)| card == HAT).map(|(_, by)| by).collect();
            assert_eq!(hats, [&Some(by(HAT, radiant))], "Radiant {radiant}: {made:?}");
            assert_eq!(credited(&made, &by(BOOK_WORM, false)), 2, "{made:?}");
            assert_eq!(made.len(), 3, "{made:?}");
        }
    }

    /// Every grant any card registers, on either face, worn by a Unit with no text of its own that then dies:
    /// each card its hook makes names the granter on the grant's face, never the wearer, so no card a grant
    /// makes (a Scandalous Top Hat, a Book) is filed as the wearer's output (R4679000), whichever card grants
    /// it later.
    #[test]
    fn r5696000_every_registered_grant_credits_what_it_makes_to_its_granter() {
        register_all();
        let mut granted_makers = 0;
        for (def_id, scripts) in jackioh_engine::scripts::registered_scripts() {
            for (radiant, face) in [(false, &scripts.base), (true, &scripts.radiant)] {
                for key in face.grants.keys() {
                    let grant = format!("{def_id}#{key}");
                    let mut s = scenario(json!({
                        "seed": "r5696000-sweep",
                        "p1": {
                            "hand": [FILLER],
                            "field": ["stand-in (2) 2/2"],
                            "library": [FILLER, FILLER, FILLER],
                        },
                        "p2": { "hand": [FILLER], "field": ["stand-in (2) 2/2"], "library": [FILLER, FILLER] },
                    }));
                    let wearer = s.unit_at(P1, 1).id;
                    run(
                        &mut s,
                        &[grant_ability(json_as(json!({
                            "instanceId": wearer,
                            "grant": grant,
                            "radiant": radiant,
                        })))],
                    );
                    let before = s.state().makers.clone();
                    kill(&mut s, &wearer);
                    let made: Vec<(&String, MadeBy)> = s
                        .state()
                        .makers
                        .iter()
                        .filter(|(card, _)| !before.contains_key(*card))
                        .map(|(card, maker)| (card, made_by(maker)))
                        .collect();
                    for (card, maker) in &made {
                        assert_eq!(
                            *maker,
                            by(&def_id, radiant),
                            "{grant} (Radiant {radiant}) made {card}, credited to {maker:?}"
                        );
                    }
                    granted_makers += usize::from(!made.is_empty());
                }
            }
        }
        // Scandalous Top Hat and both Permanent classmen make cards on both faces.
        assert!(granted_makers >= 6, "only {granted_makers} grant(s) made a card");
    }

    #[test]
    fn r5696000_permanent_underclassmans_and_upperclassmans_grants_credit_their_own_cards() {
        let made = wearer_dies(&[(BOOK_DEATH, false)]);
        assert_eq!(credited(&made, &by(UNDERCLASSMAN, false)), 1, "{made:?}");
        assert_eq!(credited(&made, &by(BOOK_WORM, false)), 2, "{made:?}");
        assert_eq!(made.len(), 3, "{made:?}");

        let made = wearer_dies(&[(FUSED_BOOK_DEATH, true)]);
        assert_eq!(credited(&made, &by(UPPERCLASSMAN, true)), 1, "{made:?}");
        assert_eq!(credited(&made, &by(BOOK_WORM, false)), 2, "{made:?}");
        assert_eq!(made.len(), 3, "{made:?}");
    }
}

mod r9123000_sides_and_activates {
    use super::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const FILLER: &str = "core-005"; // Stockpile: a cheap Spell that keeps a library or a hand.
    const PUNISH: &str = "classic-020"; // The Power to Punish: Activate: Choose one of three.
    const CONTRAPTION: &str = "vainglorious-116"; // Contraption: its Activate asks for a Trap, then a scout.
    const GOLD_TREANT: &str = "vainglorious-141"; // Gold Treant: either side of the board; Radiant, its own.
    const PLAIN_UNIT: &str = "core-008";
    const DAMAGE: &str = "deal damage";
    const DISCARD: &str = "opponent discards";

    fn step(reader: &mut SummaryReader, s: &mut Scenario, verb: impl FnOnce(&mut Scenario)) {
        let before = s.state().clone();
        let from = s.events().len();
        verb(s);
        reader.step(&before, s.last_action(), &s.events()[from..], s.state());
    }

    fn table(hand: Value) -> Scenario {
        register_all();
        let library = vec![FILLER; 8];
        let mut s = scenario(json!({
            "seed": "r9123000",
            "p1": { "mana": 10, "hand": hand, "library": library },
            "p2": { "hand": [FILLER, FILLER, FILLER], "library": library },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn uses(reader: &SummaryReader, player: PlayerId) -> Vec<Option<Vec<AbilityUse>>> {
        reader
            .seat(player, Vec::new())
            .played_variants
            .unwrap_or_default()
            .into_iter()
            .map(|variant| variant.and_then(|variant| variant.activated))
            .collect()
    }

    fn used(ability: &str, modes: &[&str]) -> AbilityUse {
        AbilityUse {
            ability: ability.to_string(),
            modes: modes.iter().map(|mode| mode.to_string()).collect(),
        }
    }

    fn sides(reader: &SummaryReader) -> Vec<Option<bool>> {
        reader
            .seat(P1, Vec::new())
            .played_variants
            .unwrap_or_default()
            .into_iter()
            .map(|variant| variant.and_then(|variant| variant.other_side))
            .collect()
    }

    fn hit_hero() -> Value {
        json!({ "modes": [DAMAGE], "targets": pick::hero("p2") })
    }

    #[test]
    fn r9123000_each_activate_joins_its_card_s_play_with_the_option_chosen() {
        let mut s = table(json!([PUNISH, FILLER]));
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(PUNISH, json!({}));
        });
        // Played and not used yet: a card with an Activate, unlike one with none.
        assert_eq!(uses(&reader, P1), [Some(vec![])]);
        for (at, choice) in [hit_hero(), json!({ "modes": [DISCARD] }), hit_hero()].into_iter().enumerate() {
            if at > 0 {
                step(&mut reader, &mut s, |s| {
                    s.end_turn();
                });
                step(&mut reader, &mut s, |s| {
                    s.end_turn();
                });
            }
            step(&mut reader, &mut s, |s| {
                s.activate(PUNISH, choice);
            });
        }
        assert_eq!(
            uses(&reader, P1),
            [Some(vec![used("punish", &[DAMAGE]), used("punish", &[DISCARD]), used("punish", &[DAMAGE])])]
        );
        // No part of the play's own choice.
        let variant = reader.seat(P1, Vec::new()).played_variants.unwrap()[0].clone().unwrap();
        assert_eq!(variant.label(), "");
        assert_eq!(reader.seat(P2, Vec::new()).played_variants, None);
    }

    #[test]
    fn r9123000_an_option_asked_while_the_activate_resolves_is_that_use_s() {
        let mut s = table(json!([CONTRAPTION, FILLER]));
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(CONTRAPTION, json!({}));
        });
        step(&mut reader, &mut s, |s| {
            s.activate(CONTRAPTION, json!({ "ability": "tinker" }));
        });
        let trap = s.prompt_modes()[0].clone();
        step(&mut reader, &mut s, |s| {
            s.answer(pick::mode(&trap));
        });
        step(&mut reader, &mut s, |s| {
            s.answer(pick::mode("mine"));
        });
        // The Discover is a pick (R4672002); the Choose one is the use's option.
        assert_eq!(uses(&reader, P1), [Some(vec![used("tinker", &["mine"])])]);
        let picks = reader.seat(P1, Vec::new()).picks.expect("the Discover's pick");
        assert_eq!(picks[0].picked, [trap]);
    }

    #[test]
    fn r9123000_only_the_seat_that_played_the_card_is_credited_and_a_card_with_no_activate_keeps_none() {
        // Dealt onto the field, no play of the seat's holds it.
        register_all();
        let mut s = scenario(json!({
            "p1": { "mana": 10, "hand": [PLAIN_UNIT, FILLER], "backrow": [PUNISH], "library": [FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
        }));
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(PLAIN_UNIT, json!({ "zone": 1 }));
        });
        step(&mut reader, &mut s, |s| {
            s.activate(PUNISH, hit_hero());
        });
        assert_eq!(reader.seat(P1, Vec::new()).played_variants, None);

        // The opponent's use of a card it took is not its player's.
        let mut s = table(json!([PUNISH, FILLER]));
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(PUNISH, json!({}));
        });
        let id = s.card(PUNISH).id.clone();
        let events = [GameEvent::Activated {
            player: P2,
            instance_id: id,
            def_id: PUNISH.to_string(),
            ability: "punish".to_string(),
        }];
        reader.step(s.state(), None, &events, s.state());
        assert_eq!(uses(&reader, P1), [Some(vec![])]);
        assert_eq!(reader.seat(P2, Vec::new()).played_variants, None);
    }

    #[test]
    fn r9123000_an_ability_the_card_does_not_print_is_no_choice_of_its() {
        let mut s = table(json!([PUNISH, FILLER]));
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(PUNISH, json!({}));
        });
        // A Cloaked set's Reveal (R783006) and a Starship's launch (R1852003) are the engine's.
        let events = [GameEvent::Activated {
            player: P1,
            instance_id: s.card(PUNISH).id.clone(),
            def_id: PUNISH.to_string(),
            ability: "reveal".to_string(),
        }];
        reader.step(s.state(), None, &events, s.state());
        assert_eq!(uses(&reader, P1), [Some(vec![])]);
    }

    #[test]
    fn r9123000_a_card_that_goes_on_either_side_records_the_side_it_was_played_on() {
        for (radiant, side, expected) in [(false, P1, Some(false)), (false, P2, Some(true)), (true, P1, None)]
        {
            let mut s = table(json!([{ "def": GOLD_TREANT, "radiant": radiant }, PLAIN_UNIT, FILLER]));
            let mut reader = SummaryReader::new(s.state());
            step(&mut reader, &mut s, |s| {
                s.play(GOLD_TREANT, json!({ "zone": 1, "player": side }));
            });
            assert_eq!(s.card(GOLD_TREANT).controller, side);
            step(&mut reader, &mut s, |s| {
                s.play(PLAIN_UNIT, json!({ "zone": 2 }));
            });
            let recorded = sides(&reader);
            match expected {
                Some(_) => assert_eq!(recorded, [expected, None], "radiant {radiant}, {side:?}"),
                // Its Radiant face goes on its owner's side alone: no choice.
                None => assert!(recorded.is_empty(), "{recorded:?}"),
            }
        }
    }

    const TWINSPELL: &str = "core-079"; // Twinspell: Activate, Durability; two fused have two Activates.

    /// Each Created card P1 played from its hand, with its Activate uses.
    fn created_plays(reader: &SummaryReader) -> Vec<(String, Option<Vec<AbilityUse>>)> {
        reader
            .seat(P1, Vec::new())
            .created_played
            .unwrap_or_default()
            .into_iter()
            .map(|play| (play.card, play.variant.and_then(|variant| variant.activated)))
            .collect()
    }

    fn fuse_in(s: &mut Scenario, args: subsystems::FuseArgs) -> CardInstance {
        let mut events: Vec<GameEvent> = Vec::new();
        let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
        let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
        subsystems::fuse(&mut sink, args).expect("the fused card")
    }

    fn spare(s: &mut Scenario, def_id: &str) -> CardInstance {
        new_instance(s.state_mut(), def_id, P1, Zone::Gone { player: P1 })
    }

    /// What the totals hold of `card`'s Activates, in a game P1 won.
    fn tallied(reader: &SummaryReader, card: &str) -> Vec<String> {
        let record = GameRecord {
            id: "r9809000".to_string(),
            patch: "v0.0.1".to_string(),
            source: GameSource::Live,
            mode: GameMode::Bo1,
            pilots: PerPlayer::new(Pilot::Human, Pilot::Human),
            game: GameSummary {
                first: P1,
                winner: Winner::P1,
                reason: GameOverReason::HeroDeath,
                turns: 2,
                seats: PerPlayer::new(reader.seat(P1, Vec::new()), SeatSummary::default()),
            },
            build: None,
            format: None,
        };
        let report = card_stats(&[record], &DEFAULT_CARD_STATS_FILTER);
        let row = report.choices.iter().find(|row| row.card == card).expect("the card's choices");
        row.choices.activated.keys().cloned().collect()
    }

    #[test]
    fn r9809000_a_fused_card_s_activates_join_its_play() {
        let mut s = table(json!([FILLER]));
        let fused = crate::cross::craft_fused(&mut s, P1, &[TWINSPELL, TWINSPELL]);
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(&fused.id, json!({ "zone": 1 }));
        });
        assert_eq!(created_plays(&reader), [(fused.def_id.clone(), Some(vec![]))]);
        assert_eq!(tallied(&reader, &fused.def_id), [ACTIVATED_NEVER_KEY]);
        for ability in ["echo", "echo#2"] {
            step(&mut reader, &mut s, |s| {
                s.activate(&fused.id, json!({ "ability": ability }));
            });
        }
        assert_eq!(
            created_plays(&reader),
            [(fused.def_id.clone(), Some(vec![used("echo", &[]), used("echo#2", &[])]))]
        );
        assert_eq!(tallied(&reader, &fused.def_id), ["echo", "echo#2"]);
    }

    #[test]
    fn r9809000_a_dealt_card_with_a_card_fused_into_it_keeps_its_uses() {
        let mut s = table(json!([TWINSPELL, FILLER]));
        let kept = s.card(TWINSPELL).clone();
        let ingredients = vec![spare(&mut s, TWINSPELL)];
        let fused = fuse_in(
            &mut s,
            subsystems::FuseArgs { ingredients, into: Some(kept.clone()), ..Default::default() },
        );
        assert_eq!(fused.id, kept.id);
        assert_ne!(fused.def_id, TWINSPELL);
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(&fused.id, json!({ "zone": 1 }));
        });
        step(&mut reader, &mut s, |s| {
            s.activate(&fused.id, json!({ "ability": "echo#2" }));
        });
        assert_eq!(reader.seat(P1, Vec::new()).played, std::slice::from_ref(&fused.def_id));
        assert_eq!(uses(&reader, P1), [Some(vec![used("echo#2", &[])])]);
    }

    #[test]
    fn r9809000_a_crafted_card_s_activate_joins_its_play() {
        let mut s = table(json!([FILLER]));
        // R1563008 retired the Activate hat, so only an older game's recipe has one and `craft_card` refuses it.
        let def = subsystems::craft::compile_crafted_def(&json_as(json!({
            "cost": 1, "type": "Unit", "adjective": "Pure", "noun": "Closure",
            "attack": 2, "health": 2, "keywords": [], "echo": 0,
            "hats": [{ "hat": "activate", "effects": [{ "verb": "gainArmor", "n": 3 }] }],
            "frame": "potion",
        })));
        let state = s.state_mut();
        state.transient_defs.insert(def.id.clone(), def.clone());
        let potion = new_instance(state, &def.id, P1, Zone::Hand { player: P1 });
        state.players.p1.hand.push(potion.clone());
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(&potion.id, json!({ "zone": 1 }));
        });
        assert_eq!(created_plays(&reader), [(def.id.clone(), Some(vec![]))]);
        // Its use tributes it, so the step ends with the card off the field.
        step(&mut reader, &mut s, |s| {
            s.activate(&potion.id, json!({ "ability": "tribute" }));
        });
        assert!(s.unit(P1, 1).is_none());
        assert_eq!(created_plays(&reader), [(def.id.clone(), Some(vec![used("tribute", &[])]))]);
    }

    #[test]
    fn r9809000_a_card_fused_and_cast_in_one_step_has_its_activates() {
        let mut s = table(json!([FILLER]));
        let before = s.state().clone();
        let fused = crate::cross::craft_fused(&mut s, P1, &[TWINSPELL, TWINSPELL]);
        assert!(!before.transient_defs.contains_key(&fused.def_id));
        let played: GameEvent = json_as(json!({
            "type": "cardPlayed", "player": "p1", "instanceId": fused.id, "defId": fused.def_id, "costPaid": 0,
        }));
        let mut reader = SummaryReader::new(&before);
        reader.step(&before, None, &[played], s.state());
        let made = reader.seat(P1, Vec::new()).created_used.expect("the fused card's use");
        assert_eq!(made[0].card, fused.def_id);
        assert_eq!(made[0].variant.clone().and_then(|variant| variant.activated), Some(vec![]));
    }

    #[test]
    fn r9809000_what_is_not_the_played_card_s_own_activate_joins_nothing() {
        // A fused card with no Activate keeps none.
        let mut s = table(json!([FILLER]));
        let plain = crate::cross::craft_fused(&mut s, P1, &[PLAIN_UNIT, PLAIN_UNIT]);
        let twin = crate::cross::craft_fused(&mut s, P1, &[TWINSPELL, TWINSPELL]);
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(&plain.id, json!({ "zone": 1 }));
        });
        step(&mut reader, &mut s, |s| {
            s.play(&twin.id, json!({ "zone": 1 }));
        });
        // The engine's Reveal (R783006) is no ability of the fused card's.
        let events = [GameEvent::Activated {
            player: P1,
            instance_id: twin.id.clone(),
            def_id: twin.def_id.clone(),
            ability: "reveal".to_string(),
        }];
        reader.step(s.state(), None, &events, s.state());
        assert_eq!(created_plays(&reader), [(plain.def_id, None), (twin.def_id, Some(vec![]))]);

        // R8850001: fused in play, its later uses are another card's than the one its play recorded.
        let mut s = table(json!([TWINSPELL, FILLER]));
        let mut reader = SummaryReader::new(s.state());
        step(&mut reader, &mut s, |s| {
            s.play(TWINSPELL, json!({ "zone": 1 }));
        });
        let target = s.backrow(P1, 1).expect("the Twinspell").clone();
        let ingredients = vec![spare(&mut s, TWINSPELL)];
        let fused =
            fuse_in(&mut s, subsystems::FuseArgs { ingredients, target: Some(target), ..Default::default() });
        step(&mut reader, &mut s, |s| {
            s.activate(&fused.id, json!({ "ability": "echo" }));
        });
        assert_eq!(reader.seat(P1, Vec::new()).played, [TWINSPELL]);
        assert_eq!(uses(&reader, P1), [Some(vec![])]);
    }

    /// R9123001 keys a use by its ability id, `:` and its options, and the seats that made none by `never`.
    #[test]
    fn r9123001_no_card_s_ability_id_holds_the_key_s_join_or_reads_never() {
        use jackioh_engine::script::activation_decls;
        register_all();
        let mut abilities = 0;
        for id in CATALOG.keys() {
            let Some(entry) = jackioh_engine::scripts::registered_entry(id) else {
                continue;
            };
            for decl in activation_decls(&entry.base).into_iter().chain(activation_decls(&entry.radiant)) {
                abilities += 1;
                assert!(!decl.id.contains(ACTIVATED_OPTIONS_JOIN), "{id}'s {}", decl.id);
                assert_ne!(decl.id, ACTIVATED_NEVER_KEY, "{id}");
            }
        }
        assert!(abilities > 0);
    }
}
