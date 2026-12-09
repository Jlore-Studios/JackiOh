//! The C boundary's native tests (#3093): each export, called through the memory interface with JSON
//! text, answers what `jackioh-wasm-core`'s body answers for the same JSON. The browser module (wasm-bindgen) wraps the same bodies, so this holds
//! the second wrapper to them, and `crates/wasm/tests/export_parity.rs` holds its list of exports to the
//! browser module's.

use serde_json::{Value, json};

use super::*;

/// What a binding returned: its status and the text it left in the result buffer.
#[derive(Debug, PartialEq)]
struct Answer {
    status: i32,
    text: String,
}

/// What a body's answer should read as: `STATUS_OK` and its text, or `STATUS_FAILED` and its message.
fn expect(result: Result<String, String>) -> Answer {
    match result {
        Ok(text) => Answer {
            status: STATUS_OK,
            text,
        },
        Err(text) => Answer {
            status: STATUS_FAILED,
            text,
        },
    }
}

/// The result buffer, read as a host reads it: `jackioh_result_len()` bytes at `jackioh_result_ptr()`.
fn answered(status: i32) -> Answer {
    let len = jackioh_result_len();
    let bytes = if len == 0 {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(jackioh_result_ptr(), len) }.to_vec()
    };
    Answer {
        status,
        text: String::from_utf8(bytes).expect("the result is UTF-8"),
    }
}

/// Calls an export with each text as its `(ptr, len)` pair and then each number, and reads its answer.
/// `call!(export; text, text; number, number)`.
macro_rules! call {
    ($export:ident; $($text:expr),* ; $($number:expr),*) => {{
        answered($export($($text.as_ptr(), $text.len(),)* $($number),*))
    }};
}

/// A game as the AI's decks deal it, begun, with the seat that owes an action and a legal action of it.
struct Game {
    /// `create_game`'s arguments.
    args: String,
    /// The state `begin_game` returned.
    state: String,
    seat: String,
    /// A legal action of `seat`, as `reduce` takes it.
    action: String,
}

/// The `Answer`'s text, which must have answered.
fn ok(answer: Answer) -> String {
    assert_eq!(answer.status, STATUS_OK, "{}", answer.text);
    answer.text
}

fn game() -> Game {
    init();
    let deck = |seed: &str| -> Value {
        let options = json!({ "rngSeed": seed, "size": jackioh_engine::config::DECK_SIZE }).to_string();
        let built: Value = serde_json::from_str(&ok(call!(build_ai_deck; options;))).expect("JSON");
        built["deck"].clone()
    };
    let args = json!({ "seed": "c-test", "decks": [deck("c-deck-a"), deck("c-deck-b")] }).to_string();
    let created = ok(call!(create_game; args;));
    let begun: Value = serde_json::from_str(&ok(call!(begin_game; created;))).expect("JSON");
    let state = begun["state"].to_string();
    let seat = ok(call!(seat_to_act; state;));
    assert!(
        seat == "p1" || seat == "p2",
        "a begun game owes a seat an action: {seat:?}"
    );
    let legal: Value = serde_json::from_str(&ok(call!(legal_actions; state, seat;))).expect("JSON");
    let mut action = legal[0].clone();
    assert!(
        action.is_object(),
        "a begun game offers its seat an action: {legal}"
    );
    action["playerId"] = json!(seat);
    action["nonce"] = json!("c-1");
    Game {
        args,
        state,
        seat,
        action: action.to_string(),
    }
}

#[test]
fn engine_exports_answer_what_the_core_bodies_answer() {
    let game = game();
    let Game {
        args,
        state,
        seat,
        action,
    } = &game;
    assert_eq!(call!(create_game; args;), expect(wasm_core::create_game(args)));
    assert_eq!(call!(begin_game; state;), expect(wasm_core::begin_game(state)));
    let reduced = call!(reduce; state, action;);
    assert_eq!(reduced, expect(wasm_core::reduce(state, action)));
    assert_eq!(reduced.status, STATUS_OK);
    assert!(
        !reduced.text.contains("\"error\""),
        "the legal action is taken: {}",
        reduced.text
    );
    assert_eq!(
        call!(legal_actions; state, seat;),
        expect(wasm_core::legal_actions(state, seat))
    );
    assert_eq!(
        call!(view_for; state, seat;),
        expect(wasm_core::view_for(state, seat))
    );
    assert_eq!(call!(seat_to_act; state;), expect(wasm_core::seat_to_act(state)));
    assert_eq!(call!(hash_state; state;), expect(wasm_core::hash_state(state)));
    let folded: Value = serde_json::from_str(args).expect("JSON");
    let folded = json!({ "seed": folded["seed"], "decks": folded["decks"], "log": [] }).to_string();
    assert_eq!(call!(fold; folded;), expect(wasm_core::fold(&folded)));
    assert_eq!(
        call!(last_board_for; state, seat;),
        expect(wasm_core::last_board_for(state, seat))
    );
    assert_eq!(
        call!(seat_played_by; state, "p1";),
        expect(wasm_core::seat_played_by(state, "p1"))
    );
    assert_eq!(
        call!(find_instance; state, "no-such-card";),
        expect(wasm_core::find_instance(state, "no-such-card"))
    );
    // R3100000: a begun game has no unit to attack with, so the forecast is empty and not lethal; a seat
    // that is neither p1 nor p2 is refused by the body, as the status here.
    let forecast = call!(combat_forecast; state, seat;);
    assert_eq!(forecast, expect(wasm_core::combat_forecast(state, seat)));
    assert_eq!(forecast.text, r#"{"attacks":[],"lethal":false}"#);
    let refused = call!(combat_forecast; state, "p3";);
    assert_eq!(refused, expect(wasm_core::combat_forecast(state, "p3")));
    assert_eq!(refused.status, STATUS_FAILED);
    assert_eq!(
        call!(deal_emote_hand; "c-seed", "p2";),
        expect(wasm_core::deal_emote_hand("c-seed", "p2"))
    );
    // A replay is opened from a record and its pages read from checkpoints, which `{}` is neither.
    let opened = call!(replay_open; "{}", "{}";);
    assert_eq!(opened, expect(wasm_core::replay_open("{}", "{}")));
    assert_eq!(opened.status, STATUS_FAILED);
    let paged = call!(replay_page; "{}", "p1"; 0, 10);
    assert_eq!(paged, expect(wasm_core::replay_page("{}", "p1", 0, 10)));
    assert_eq!(paged.status, STATUS_FAILED);
}

#[test]
fn ai_exports_answer_what_the_core_bodies_answer() {
    let game = game();
    let Game { state, seat, .. } = &game;
    let owes = call!(ai_to_act; state, seat;);
    assert_eq!(
        owes,
        expect(wasm_core::ai_to_act(state, seat).map(|owes| owes.to_string()))
    );
    assert!(owes.text == "true" || owes.text == "false", "{}", owes.text);
    // A small budget, so the debug build's search is quick; the options carry no clock.
    let options = json!({
        "rngSeed": "c-ai",
        "rngCursor": 0,
        "budget": {
            "nodes": 40, "lethalNodes": 10, "determinizations": 1, "beamWidth": 2,
            "rootBranching": 3, "branching": 2, "maxDepth": 2, "finalists": 1,
        },
    })
    .to_string();
    // This module has no clock: `deadline_ms` changes nothing.
    let decided = call!(ai_decide; state, seat, options; 5000.0);
    assert_eq!(
        decided,
        expect(wasm_core::ai_decide(state, seat, &options, 0.0, || 0.0))
    );
    assert_eq!(decided, call!(ai_decide; state, seat, options; 0.0));
    assert_eq!(decided.status, STATUS_OK, "{}", decided.text);
    let sure = call!(lethal_hint; state, seat; 5000.0);
    assert_eq!(
        sure,
        expect(wasm_core::lethal_hint(state, seat, 0.0, || 0.0).map(|sure| sure.to_string()))
    );
    assert!(sure.text == "true" || sure.text == "false", "{}", sure.text);
    let deck_options = json!({ "rngSeed": "c-deck", "size": jackioh_engine::config::DECK_SIZE }).to_string();
    let deck = call!(build_ai_deck; deck_options;);
    assert_eq!(deck, expect(wasm_core::build_ai_deck(&deck_options)));
    assert_eq!(deck.status, STATUS_OK, "{}", deck.text);
    assert_eq!(
        call!(choose_action; state, seat, "c-choose"; 0.0),
        expect(wasm_core::choose_action(state, seat, "c-choose", 0.0))
    );
    // A cursor that is not a whole number is refused by the body, as the status here.
    let refused = call!(choose_action; state, seat, "c-choose"; 0.5);
    assert_eq!(
        refused,
        expect(wasm_core::choose_action(state, seat, "c-choose", 0.5))
    );
    assert_eq!(refused.status, STATUS_FAILED);
}

#[test]
fn static_exports_answer_what_the_core_bodies_answer() {
    init();
    assert_eq!(call!(catalog;;), expect(wasm_core::catalog()));
    assert_eq!(call!(catalog;;).status, STATUS_OK);
    assert_eq!(call!(catalog_version;;), expect(Ok(wasm_core::catalog_version())));
    assert_eq!(call!(carried_versions;;), expect(wasm_core::carried_versions()));
    let constants = call!(constants;;);
    assert_eq!(constants, expect(wasm_core::constants()));
    // A host reads a number by the name the web reads it by, and the AI's and the run's beside them.
    let constants: Value = serde_json::from_str(&ok(constants)).expect("JSON");
    assert_eq!(constants["DECK_SIZE"], json!(jackioh_engine::config::DECK_SIZE));
    assert!(constants["AI_BUDGET"].is_object() && constants["RUN"].is_object());
    // And the shared logic's (#3098), by the names the server's config holds them under.
    assert_eq!(
        constants["SERIES_WINS_NEEDED"],
        json!(jackioh_shared::config::SERIES_WINS_NEEDED)
    );
    assert_eq!(call!(engine_tables;;), expect(wasm_core::engine_tables()));
    let validated = call!(validator; "normalizeName", "\"ab\"";);
    assert_eq!(validated, expect(wasm_core::validator("normalizeName", "\"ab\"")));
    assert_eq!(validated.status, STATUS_OK, "{}", validated.text);
    // A recipe and a fixture that are not ones are refused by the bodies, as the status here.
    let crafted = answered(craft_preview("{}".as_ptr(), 2, 1.0, "{}".as_ptr(), 2));
    assert_eq!(crafted, expect(wasm_core::craft_preview("{}", 1.0, "{}")));
    assert_eq!(crafted.status, STATUS_FAILED);
    // No set to preview is no preview, which every module takes: the result is empty.
    assert_eq!(
        call!(preview_sets; "[]";),
        Answer {
            status: STATUS_OK,
            text: String::new()
        }
    );
    assert_eq!(jackioh_result_len(), 0);
}

#[test]
fn face_export_answers_what_the_core_body_answers() {
    init();
    let card = r#"{ "call": "card", "locale": "zh-CN", "source": { "defId": "core-020", "radiant": true } }"#;
    let answer = call!(face; card;);
    assert_eq!(answer, expect(wasm_core::face(card)));
    assert_eq!(answer.status, STATUS_OK, "{}", answer.text);
    let printed: Value = serde_json::from_str(&answer.text).expect("JSON");
    assert_eq!(printed["answer"], "face");
    assert_eq!(printed["face"]["defId"], "core-020");
    // The words are the reader's: a reader of Chinese reads the card from the Chinese table.
    assert_ne!(printed["face"]["name"], "Pointmaster");
    // A call that does not parse is the one failure.
    let broken = call!(face; "{}";);
    assert_eq!(broken, expect(wasm_core::face("{}")));
    assert_eq!(broken.status, STATUS_FAILED);
}

#[test]
fn game_log_export_answers_what_the_core_body_answers() {
    init();
    let gap = r#"{ "call": "gap", "locale": "zh-CN" }"#;
    let answer = call!(game_log; gap;);
    assert_eq!(answer, expect(wasm_core::log(gap)));
    assert_eq!(answer.status, STATUS_OK, "{}", answer.text);
    let line: Value = serde_json::from_str(&answer.text).expect("JSON");
    assert_eq!(line["answer"], "line");
    assert_eq!(line["line"]["event"], "gap");
    // The words are the reader's: a reader of Chinese reads the line in Chinese.
    assert_ne!(line["line"]["text"]["full"], "Some events may be missing here");
    // A call that does not parse is the one failure.
    let broken = call!(game_log; "{}";);
    assert_eq!(broken, expect(wasm_core::log("{}")));
    assert_eq!(broken.status, STATUS_FAILED);
}

#[test]
fn series_export_answers_what_the_core_body_answers() {
    init();
    let started = r#"{
        "call": "newSeries", "now": 1700000000000,
        "input": {
            "seriesId": "series-1", "firstMatchId": "match-1", "seedBase": "seed",
            "catalogVersion": "v1", "ranked": false,
            "sides": [
                { "profileId": "alice", "trio": { "name": "a", "decks": [
                    { "name": "a0", "cards": ["x"] }, { "name": "a1", "cards": ["x"] }, { "name": "a2", "cards": ["x"] } ] } },
                { "profileId": "bob", "trio": { "name": "b", "decks": [
                    { "name": "b0", "cards": ["y"] }, { "name": "b1", "cards": ["y"] }, { "name": "b2", "cards": ["y"] } ] } }
            ]
        }
    }"#;
    let answer = call!(series; started;);
    assert_eq!(answer, expect(wasm_core::series(started)));
    assert_eq!(answer.status, STATUS_OK, "{}", answer.text);
    // The row it answered is the next call's argument, and a rules refusal is an answer, not a failure.
    let row: Value = serde_json::from_str(&answer.text).expect("JSON");
    assert_eq!(row["row"]["status"], "picking");
    let sealed = json!({ "call": "pickDeck", "series": row["row"], "seat": "p1", "slot": 1, "now": 1700000000001_i64 });
    let picked = ok(call!(series; sealed.to_string();));
    let again = json!({
        "call": "pickDeck", "series": serde_json::from_str::<Value>(&picked).expect("JSON")["row"],
        "seat": "p1", "slot": 0, "now": 1700000000002_i64,
    })
    .to_string();
    let refused = call!(series; again;);
    assert_eq!(refused, expect(wasm_core::series(&again)));
    assert_eq!(refused.status, STATUS_OK, "{}", refused.text);
    assert!(refused.text.contains("pick_sealed"), "{}", refused.text);
    // A call that does not parse is the one failure.
    let broken = call!(series; "{}";);
    assert_eq!(broken, expect(wasm_core::series("{}")));
    assert_eq!(broken.status, STATUS_FAILED);
}

#[test]
fn loadout_export_answers_what_the_core_body_answers() {
    let game = game();
    // The deal of the begun game, then what p1's view shows of it, then the picks due for those cards: each
    // answer is the next call's argument, and the host keeps the `sent` set between calls.
    let deal =
        json!({ "call": "dealtCards", "state": serde_json::from_str::<Value>(&game.state).expect("JSON") })
            .to_string();
    let dealt = call!(loadout; deal;);
    assert_eq!(dealt, expect(wasm_core::loadout(&deal)));
    assert_eq!(dealt.status, STATUS_OK, "{}", dealt.text);
    let dealt: Value = serde_json::from_str(&dealt.text).expect("JSON");
    assert!(dealt["dealt"].as_object().is_some_and(|cards| !cards.is_empty()));

    let view = ok(call!(view_for; game.state, "p1";));
    let shown_call = json!({
        "call": "shownDefs", "view": serde_json::from_str::<Value>(&view).expect("JSON"), "dealt": dealt["dealt"],
    })
    .to_string();
    let shown = call!(loadout; shown_call;);
    assert_eq!(shown, expect(wasm_core::loadout(&shown_call)));
    assert_eq!(shown.status, STATUS_OK, "{}", shown.text);
    let shown: Value = serde_json::from_str(&shown.text).expect("JSON");
    let first = shown["shown"][0].clone();
    assert!(first.is_array(), "p1's opening hand shows: {shown}");

    let seat =
        json!({ "table": "t", "field": "f", "cardBack": "b", "foil": "o", "finish": "i", "border": "r" });
    let own = json!({ "seat": seat, "cards": [{ "cardId": first[1], "foil": "foil-cracked-ice" }] });
    let theirs = json!({ "seat": seat });
    let loadouts = if first[0] == "p1" {
        json!([own, theirs])
    } else {
        json!([theirs, own])
    };
    let due_call = json!({ "call": "cardsDue", "shown": shown["shown"], "loadouts": loadouts }).to_string();
    let due = call!(loadout; due_call;);
    assert_eq!(due, expect(wasm_core::loadout(&due_call)));
    assert_eq!(due.status, STATUS_OK, "{}", due.text);
    let due: Value = serde_json::from_str(&due.text).expect("JSON");
    assert_eq!(due["due"]["cards"][0]["cards"][0]["foil"], "foil-cracked-ice");
    // Handed back, the same pairs are not due again.
    let again =
        json!({ "call": "cardsDue", "shown": shown["shown"], "loadouts": loadouts, "sent": due["due"]["sent"] })
            .to_string();
    let none = ok(call!(loadout; again;));
    assert_eq!(
        serde_json::from_str::<Value>(&none).expect("JSON")["due"]["cards"],
        json!([])
    );
    // What a seat wears when its match starts (R1834002): the picks the host read in, the loadout out. A seat
    // that owns nothing wears the defaults, and the stamp its card earned goes with it (R3013002).
    let freeze = json!({
        "call": "freezeSeat", "deckCards": ["core-001"],
        "picks": { "stamps": [{ "cardId": "core-001", "stamp": 2 }] },
    })
    .to_string();
    let frozen = call!(loadout; freeze;);
    assert_eq!(frozen, expect(wasm_core::loadout(&freeze)));
    assert_eq!(frozen.status, STATUS_OK, "{}", frozen.text);
    let frozen: Value = serde_json::from_str(&frozen.text).expect("JSON");
    assert_eq!(
        frozen["frozen"]["stamps"],
        json!([{ "cardId": "core-001", "stamp": 2 }])
    );
    // A call that does not parse is the one failure.
    let broken = call!(loadout; "{}";);
    assert_eq!(broken, expect(wasm_core::loadout("{}")));
    assert_eq!(broken.status, STATUS_FAILED);
}

#[test]
fn host_export_answers_what_the_core_body_answers() {
    init();
    // The rematch window and the refusal before an offer are data in, data out (#3101).
    let window = r#"{ "call": "rematchWindow", "finishedAt": 1700000000000, "now": 1700000000001 }"#;
    let answer = call!(host; window;);
    assert_eq!(answer, expect(wasm_core::host(window)));
    assert_eq!(answer.status, STATUS_OK, "{}", answer.text);
    assert_eq!(
        serde_json::from_str::<Value>(&answer.text).expect("JSON")["open"],
        true
    );
    let double = r#"{ "call": "checkOffer", "facts": {
        "stakes": 2, "ranked": false, "finished": true, "seriesGame": false, "catalogCurrent": true } }"#;
    let refused = call!(host; double;);
    assert_eq!(refused, expect(wasm_core::host(double)));
    assert_eq!(refused.status, STATUS_OK, "{}", refused.text);
    assert!(
        refused.text.contains("double_requires_ranked"),
        "{}",
        refused.text
    );
    // A call that does not parse is the one failure.
    let broken = call!(host; "{}";);
    assert_eq!(broken, expect(wasm_core::host("{}")));
    assert_eq!(broken.status, STATUS_FAILED);
}

#[test]
fn ranked_export_answers_what_the_core_body_answers() {
    init();
    let plan =
        json!({ "call": "planSeason", "patchVersion": "v0.3.1", "seasons": [], "nowMs": 1700000000000_i64 })
            .to_string();
    let planned = call!(ranked; plan;);
    assert_eq!(planned, expect(wasm_core::ranked(&plan)));
    assert_eq!(planned.status, STATUS_OK, "{}", planned.text);
    let planned: Value = serde_json::from_str(&planned.text).expect("JSON");
    assert_eq!(planned["season"]["season"]["id"], "v0.3");
    // The season it answered is the next call's argument, with the sides it rates.
    let side = |id: &str| json!({ "side": { "kind": "player", "profileId": id }, "glicko": { "rating": 1000.0, "deviation": 350.0, "volatility": 0.06 } });
    let game = json!({ "call": "rateGame", "game": {
        "standings": [], "sides": [side("a"), side("b")], "winnerSide": 1, "reason": "hero-death",
        "season": planned["season"]["season"], "ladder": "random", "nowMs": 1700000000000_i64 } })
    .to_string();
    let rated = call!(ranked; game;);
    assert_eq!(rated, expect(wasm_core::ranked(&game)));
    assert_eq!(rated.status, STATUS_OK, "{}", rated.text);
    let rated: Value = serde_json::from_str(&rated.text).expect("JSON");
    assert_eq!(rated["game"]["ranks"][1]["wins"], 1);
    assert_eq!(rated["game"]["ranks"][0]["format"], "random");
    // A call that does not parse is the one failure.
    let broken = call!(ranked; "{}";);
    assert_eq!(broken, expect(wasm_core::ranked("{}")));
    assert_eq!(broken.status, STATUS_FAILED);
}

#[test]
fn bots_exports_answer_what_the_core_bodies_answer() {
    init();
    // The pool's size and the fallback wait are data in, data out (#3103).
    let target = r#"{ "call": "poolTarget", "weekly": 3 }"#;
    let answer = call!(bots; target;);
    assert_eq!(answer, expect(wasm_core::bots(target)));
    assert_eq!(answer.status, STATUS_OK, "{}", answer.text);
    assert_eq!(
        serde_json::from_str::<Value>(&answer.text).expect("JSON")["answer"],
        "count"
    );
    // R3103000: bots that are not hidden have no fallback time to wait out.
    let due = r#"{ "call": "fallbackDue", "key": "k", "now": 1700000000000, "hidden": false,
        "ticket": { "id": "t", "rating": 1500.0, "mode": "bo1", "enqueuedAt": 1700000000000 } }"#;
    let answer = call!(bots; due;);
    assert_eq!(answer, expect(wasm_core::bots(due)));
    assert_eq!(
        serde_json::from_str::<Value>(&answer.text).expect("JSON")["due"],
        true
    );
    // R1834005: the cosmetics a bot may wear are data in, data out.
    let eligible = r#"{ "call": "eligibleCosmetics", "now": 1700000000000, "owners": [] }"#;
    let answer = call!(bots; eligible;);
    assert_eq!(answer, expect(wasm_core::bots(eligible)));
    assert_eq!(answer.status, STATUS_OK, "{}", answer.text);
    assert_eq!(
        serde_json::from_str::<Value>(&answer.text).expect("JSON")["holdings"],
        json!([])
    );
    // A call that does not parse is the one failure.
    let broken = call!(bots; "{}";);
    assert_eq!(broken, expect(wasm_core::bots("{}")));
    assert_eq!(broken.status, STATUS_FAILED);
    // The decision of a bot at a seat takes the machine and its request; this module has no clock, so the
    // deadline is accepted and ignored.
    let broken = call!(bot_decide; "{}"; 0.0);
    assert_eq!(broken, expect(wasm_core::bot_decide("{}", 0.0, no_clock)));
    assert_eq!(broken.status, STATUS_FAILED);
}

#[test]
fn economy_export_answers_what_the_core_body_answers() {
    init();
    // A set track's level reward and a dev bar fill are data in, data out (#3104).
    let reward = r#"{ "call": "levelReward", "level": 10 }"#;
    let answer = call!(economy; reward;);
    assert_eq!(answer, expect(wasm_core::economy(reward)));
    assert_eq!(answer.status, STATUS_OK, "{}", answer.text);
    assert_eq!(
        serde_json::from_str::<Value>(&answer.text).expect("JSON")["reward"]["cardTokens"],
        1
    );
    // A pack opening: the records in, the grants out, and no pack held a refusal that is an answer.
    let records = json!({
        "held": 0, "owned": {}, "cosmetics": { "cards": [], "account": [] },
        "counters": { "pity": { "epic": 0, "legendary": 0, "mythic": 0 },
                      "cardBar": 0, "cosmeticBar": 0, "cosmeticCycle": 0, "chaseShard": 0 },
    });
    let open = json!({ "call": "openCardPack", "records": records, "pack": "global", "seed": "s", "now": 1 })
        .to_string();
    let refused = call!(economy; open;);
    assert_eq!(refused, expect(wasm_core::economy(&open)));
    assert_eq!(refused.status, STATUS_OK, "{}", refused.text);
    assert!(refused.text.contains("no_pack_held"), "{}", refused.text);
    let mut held = records.clone();
    held["held"] = json!(1);
    let open = json!({ "call": "openCardPack", "records": held, "pack": "global", "seed": "s", "now": 1 })
        .to_string();
    let opened = call!(economy; open;);
    assert_eq!(opened, expect(wasm_core::economy(&open)));
    assert_eq!(opened.status, STATUS_OK, "{}", opened.text);
    assert_eq!(
        serde_json::from_str::<Value>(&opened.text).expect("JSON")["opened"]["slots"]
            .as_array()
            .map(Vec::len),
        Some(5)
    );
    // A quest top-up and a finished game's pay are data in, data out (#3104).
    let top_up =
        json!({ "call": "topUpQuests", "quests": { "held": [], "nextDueAt": null }, "seed": "s", "now": 1 })
            .to_string();
    let topped = call!(economy; top_up;);
    assert_eq!(topped, expect(wasm_core::economy(&top_up)));
    assert_eq!(topped.status, STATUS_OK, "{}", topped.text);
    assert!(topped.text.contains("questDue"), "{}", topped.text);
    // A call that does not parse is the one failure.
    let broken = call!(economy; "{}";);
    assert_eq!(broken, expect(wasm_core::economy("{}")));
    assert_eq!(broken.status, STATUS_FAILED);
}

#[test]
fn run_exports_answer_what_the_core_bodies_answer() {
    init();
    let content = call!(run_content;;);
    assert_eq!(content, expect(wasm_core::run_content()));
    let content = ok(content);
    let numbers = call!(run_constants;;);
    assert_eq!(numbers, expect(wasm_core::run_constants()));
    let numbers: Value = serde_json::from_str(&ok(numbers)).expect("JSON");
    let seed = call!(run_daily_seed; "\"2026-11-01\"", "1";);
    assert_eq!(seed, expect(wasm_core::run_daily_seed("\"2026-11-01\"", "1")));
    let seed: Value = serde_json::from_str(&ok(seed)).expect("JSON");
    assert_eq!(
        call!(run_seed; "\"c-source\"";),
        expect(wasm_core::run_seed("\"c-source\""))
    );

    // The setup the run's own tests use: the first cards the starter may hold, at the ladder's top.
    let access: Value = serde_json::from_str(&content).expect("JSON");
    let starter = numbers["starterSize"].as_u64().expect("starterSize") as usize;
    let setup = json!({
        "seed": seed,
        "starter": access["starterAccess"].as_array().expect("starterAccess")[..starter],
    })
    .to_string();
    let level = numbers["slotLadder"].as_array().expect("slotLadder").len();
    let unlocks = json!({ "level": level, "cards": [], "artifacts": [] }).to_string();

    let checked = call!(run_check_setup; setup, unlocks, content;);
    assert_eq!(
        checked,
        expect(wasm_core::run_check_setup(&setup, &unlocks, &content))
    );
    assert_eq!(checked.text, "null", "the setup may start a run");
    let starter_json = serde_json::from_str::<Value>(&setup).expect("JSON")["starter"].to_string();
    let filled = call!(run_slot_fill; starter_json, "1", content;);
    assert_eq!(
        filled,
        expect(wasm_core::run_slot_fill(&starter_json, "1", &content))
    );
    let created = call!(run_create; setup, unlocks, content;);
    assert_eq!(created, expect(wasm_core::run_create(&setup, &unlocks, &content)));
    let created: Value = serde_json::from_str(&ok(created)).expect("JSON");
    let state = created["state"].to_string();
    assert_ne!(state, "null", "{created}");

    let action = json!({ "type": "go", "col": 0 }).to_string();
    // The fold before the reduce: both answer the state after the move, so a fold that answered
    // nothing would leave the reduce's answer standing in the buffer and match it.
    let file = json!({
        "setup": serde_json::from_str::<Value>(&setup).expect("JSON"),
        "unlocks": serde_json::from_str::<Value>(&unlocks).expect("JSON"),
        "log": [serde_json::from_str::<Value>(&action).expect("JSON")],
    })
    .to_string();
    let folded = call!(run_fold; file, content;);
    assert_eq!(folded, expect(wasm_core::run_fold(&file, &content)));
    // Another export between the fold and the reduce, so the result buffer holds other text than the
    // state after the move, and a reduce that answered nothing would answer that text (#5470).
    let version = serde_json::to_string(&ok(call!(catalog_version;;))).expect("JSON");
    let reduced = call!(run_reduce; state, content, action;);
    assert_eq!(reduced, expect(wasm_core::run_reduce(&state, &content, &action)));
    let reduced: Value = serde_json::from_str(&ok(reduced)).expect("JSON");
    let after = reduced["state"].to_string();
    assert_ne!(after, "null", "{reduced}");
    // R3496000: this build's own version answers its content, like `run_content`.
    assert_eq!(
        call!(run_content_at; version;),
        expect(wasm_core::run_content_at(&version))
    );
    // R6063507: and the Sovereigns' content, which holds their encounters.
    let sovereigns = call!(run_sovereigns_content_at; version;);
    assert_eq!(sovereigns, expect(wasm_core::run_sovereigns_content_at(&version)));
    assert!(ok(sovereigns).contains("\"encounters\""));
    let fight = call!(run_fight_setup; after, content;);
    assert_eq!(fight, expect(wasm_core::run_fight_setup(&after, &content)));
    assert_ne!(ok(fight), "null", "the first move meets a fight");
    // A game with no result to report is refused in the returned value, not as the status.
    let human = "\"p1\"";
    assert_eq!(
        call!(run_fight_report; "{}", human;),
        expect(wasm_core::run_fight_report("{}", human))
    );
    assert_eq!(
        call!(run_score; state, content;),
        expect(wasm_core::run_score(&state, &content))
    );
    assert_eq!(call!(run_embers; "250";), expect(wasm_core::run_embers("250")));
    assert_eq!(
        call!(run_max_hp; state, content;),
        expect(wasm_core::run_max_hp(&state, &content))
    );
    assert_eq!(
        call!(run_shop_prices; state, content;),
        expect(wasm_core::run_shop_prices(&state, &content))
    );
    assert_eq!(
        call!(run_level_cost; "1";),
        expect(wasm_core::run_level_cost("1"))
    );
}

#[test]
fn r3496000_run_content_at_answers_the_carried_and_current_versions_and_null_for_unknown() {
    // R3496000: a run folds under the catalog version it started on, from the versions this build
    // carries; one it does not carry answers `null`.
    init();
    let version = ok(call!(catalog_version;;));
    let quoted = serde_json::to_string(&version).expect("JSON");
    let at_current = call!(run_content_at; quoted;);
    assert_eq!(at_current, expect(wasm_core::run_content_at(&quoted)));
    assert_eq!(at_current, expect(wasm_core::run_content()));
    assert_eq!(at_current.status, STATUS_OK);
    assert_ne!(ok(at_current), "null");

    let carried: Vec<String> = serde_json::from_str(&ok(call!(carried_versions;;))).expect("JSON");
    let oldest = carried.first().expect("a carried version");
    let quoted = serde_json::to_string(oldest).expect("JSON");
    let at_carried = call!(run_content_at; quoted;);
    assert_eq!(at_carried, expect(wasm_core::run_content_at(&quoted)));
    assert_eq!(at_carried.status, STATUS_OK);
    let content: Value = serde_json::from_str(&ok(at_carried)).expect("JSON");
    assert!(
        content["pool"].as_array().is_some_and(|pool| !pool.is_empty()),
        "{oldest} carries a pool"
    );

    let unknown = call!(run_content_at; "\"v0.0.0-unknown\"";);
    assert_eq!(unknown, expect(wasm_core::run_content_at("\"v0.0.0-unknown\"")));
    assert_eq!(unknown.status, STATUS_OK);
    assert_eq!(unknown.text, "null");
}

#[test]
fn assault_exports_answer_what_the_core_bodies_answer() {
    init();
    let date = "\"2026-11-23\"";
    let seed = call!(assault_day_seed; date;);
    assert_eq!(seed, expect(wasm_core::assault_day_seed(date)));
    let _seed_val: Value = serde_json::from_str(&ok(seed)).expect("JSON");

    let deck = call!(assault_day_deck; date;);
    assert_eq!(deck, expect(wasm_core::assault_day_deck(date)));
    let deck_text = ok(deck);
    let deck_cards: Vec<String> = serde_json::from_str(&deck_text).expect("JSON");

    let content = call!(assault_content;;);
    assert_eq!(content, expect(wasm_core::assault_content()));
    let content = ok(content);

    let numbers = call!(assault_constants;;);
    assert_eq!(numbers, expect(wasm_core::assault_constants()));

    let day = call!(assault_day; date, content;);
    assert_eq!(day, expect(wasm_core::assault_day(date, &content)));
    let day = ok(day);

    let catalog_raw = ok(call!(catalog;;));
    let cat_content = call!(assault_catalog_content; catalog_raw;);
    assert_eq!(
        cat_content,
        expect(wasm_core::assault_catalog_content(&catalog_raw))
    );
    let ph_content = call!(assault_placeholder_content; catalog_raw;);
    assert_eq!(
        ph_content,
        expect(wasm_core::assault_placeholder_content(&catalog_raw))
    );

    let setup = json!({
        "date": "2026-11-23",
        "deck": deck_cards,
        "source": "dayDeck",
        "startLevel": 1,
        "attempt": 1,
    })
    .to_string();
    let record = json!({
        "date": "2026-11-23",
        "best": 0,
        "checkpoints": [],
        // R4579002: the day's record at the attempt's start, before it counts.
        "attempts": 0,
        "repelledOn": null,
    })
    .to_string();

    let created = call!(assault_create; setup, record, day;);
    assert_eq!(created, expect(wasm_core::assault_create(&setup, &record, &day)));
    let created: Value = serde_json::from_str(&ok(created)).expect("JSON");
    let state = created["state"].to_string();
    assert_ne!(state, "null", "{created}");

    let action = json!({ "kind": "fight" }).to_string();
    let file = json!({
        "version": ok(call!(catalog_version;;)),
        "setup": serde_json::from_str::<Value>(&setup).expect("JSON"),
        "record": serde_json::from_str::<Value>(&record).expect("JSON"),
        "actions": [serde_json::from_str::<Value>(&action).expect("JSON")],
    })
    .to_string();

    let folded = call!(assault_fold; file, day;);
    assert_eq!(folded, expect(wasm_core::assault_fold(&file, &day)));
    // Another export between the fold and the reduce, so the result buffer holds other text than the
    // state after the move, and a reduce that answered nothing would answer that text (#5470).
    let version = serde_json::to_string(&ok(call!(catalog_version;;))).expect("JSON");

    let reduced = call!(assault_reduce; state, day, action;);
    assert_eq!(reduced, expect(wasm_core::assault_reduce(&state, &day, &action)));
    let reduced: Value = serde_json::from_str(&ok(reduced)).expect("JSON");
    let after = reduced["state"].to_string();
    assert_ne!(after, "null", "{reduced}");

    let fight = call!(assault_fight_setup; after, day;);
    assert_eq!(fight, expect(wasm_core::assault_fight_setup(&after, &day)));
    assert_ne!(ok(fight), "null", "fighting state meets a fight");

    let rec = call!(assault_record; record, after;);
    assert_eq!(rec, expect(wasm_core::assault_record(&record, &after)));

    let human = "\"p1\"";
    assert_eq!(
        call!(assault_fight_report; "{}", human;),
        expect(wasm_core::assault_fight_report("{}", human))
    );

    assert_eq!(
        call!(assault_content_at; version;),
        expect(wasm_core::assault_content_at(&version))
    );
    let unknown = "\"v0.0.0-unknown\"";
    assert_eq!(
        call!(assault_content_at; unknown;),
        expect(wasm_core::assault_content_at(unknown))
    );
}

#[test]
fn duos_exports_play_a_game_through_the_core_bodies() {
    init();
    let deck = |seed: &str| -> Value {
        let options = json!({ "rngSeed": seed, "size": jackioh_engine::config::DECK_SIZE }).to_string();
        let built: Value = serde_json::from_str(&ok(call!(build_ai_deck; options;))).expect("JSON");
        built["deck"].clone()
    };
    let options = json!({
        "seed": "duos-c-test",
        "decks": {
            "a1": deck("duos-c-a1"), "a2": deck("duos-c-a2"),
            "b1": deck("duos-c-b1"), "b2": deck("duos-c-b2"),
        },
    })
    .to_string();
    let created = call!(duos_create; options;);
    assert_eq!(created, expect(wasm_core::duos_create(&options)));
    let created = ok(created);
    let begun = call!(duos_begin; created;);
    assert_eq!(begun, expect(wasm_core::duos_begin(&created)));
    let begun = ok(begun);
    let begun: Value = serde_json::from_str(&begun).expect("JSON");
    let state = begun["state"].to_string();
    let mut acted: Option<(String, Value)> = None;
    for seat in ["a1", "a2", "b1", "b2"] {
        let legal = call!(duos_legal_actions; state, seat;);
        assert_eq!(legal, expect(wasm_core::duos_legal_actions(&state, seat)));
        assert_eq!(legal.status, STATUS_OK, "{}", legal.text);
        if acted.is_none() {
            let bodies: Value = serde_json::from_str(&legal.text).expect("JSON");
            if let Some(first) = bodies.as_array().and_then(|bodies| bodies.first()).cloned() {
                acted = Some((seat.to_owned(), first));
            }
        }
    }
    let (seat, first) = acted.expect("a begun duos game offers an action");
    let action = json!({ "seat": seat, "nonce": "duos-c-1", "body": first }).to_string();
    let reduced = call!(duos_reduce; state, action;);
    assert_eq!(reduced, expect(wasm_core::duos_reduce(&state, &action)));
    assert_eq!(reduced.status, STATUS_OK, "{}", reduced.text);
    assert!(
        !reduced.text.contains("\"error\""),
        "the legal action is taken: {}",
        reduced.text
    );
    for seat in ["a1", "a2", "b1", "b2"] {
        let viewed = call!(duos_view_for; state, seat;);
        assert_eq!(viewed, expect(wasm_core::duos_view_for(&state, seat)));
        assert_eq!(viewed.status, STATUS_OK, "{}", viewed.text);
    }
    // A bad deck is refused with its seat named (the setup check labels each deck by seat).
    let mut bad: Value = serde_json::from_str(&options).expect("JSON");
    bad["decks"]["b2"] = json!([]);
    let bad = bad.to_string();
    let refused = call!(duos_create; bad;);
    assert_eq!(refused, expect(wasm_core::duos_create(&bad)));
    assert_eq!(refused.status, STATUS_FAILED, "{}", refused.text);
    assert!(refused.text.contains("b2"), "{}", refused.text);
}

#[test]
fn memory_interface_round_trips() {
    let game = game();
    let bytes = game.state.as_bytes();
    let ptr = jackioh_alloc(bytes.len());
    assert!(!ptr.is_null());
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len()) };
    let seat = answered(seat_to_act(ptr, bytes.len()));
    unsafe { jackioh_free(ptr, bytes.len()) };
    assert_eq!(
        seat,
        Answer {
            status: STATUS_OK,
            text: game.seat
        }
    );
    // A buffer for no bytes still has an address, and a null address frees nothing.
    let empty = jackioh_alloc(0);
    assert!(!empty.is_null());
    unsafe {
        jackioh_free(empty, 0);
        jackioh_free(std::ptr::null_mut(), 0);
    }
}

#[test]
fn a_missing_or_non_utf8_argument_is_refused() {
    init();
    let missing = answered(seat_to_act(std::ptr::null(), 3));
    assert_eq!(
        missing,
        Answer {
            status: STATUS_FAILED,
            text: "seatToAct: the argument is missing".to_owned()
        }
    );
    let bad = [0x7b_u8, 0xff, 0xfe];
    let refused = answered(seat_to_act(bad.as_ptr(), bad.len()));
    assert_eq!(refused.status, STATUS_FAILED);
    assert!(
        refused.text.starts_with("seatToAct: the argument is not UTF-8"),
        "{}",
        refused.text
    );
    // No length is the empty text, whatever the address: the body then refuses it as JSON that is not.
    let empty = answered(seat_to_act(std::ptr::null(), 0));
    assert_eq!(empty, expect(wasm_core::seat_to_act("")));
    assert_eq!(empty.status, STATUS_FAILED);
}

#[test]
fn the_next_call_replaces_the_result() {
    init();
    let version = call!(catalog_version;;);
    assert_eq!(version, expect(Ok(wasm_core::catalog_version())));
    assert_eq!(jackioh_result_len(), version.text.len());
    let refused = call!(seat_to_act; "";);
    assert_eq!(refused.status, STATUS_FAILED);
    assert_ne!(refused.text, version.text);
    assert_eq!(jackioh_result_len(), refused.text.len());
    // A long answer does not leave its tail behind a short one.
    assert!(call!(constants;;).text.len() > version.text.len());
    assert_eq!(call!(catalog_version;;), version);
}

/// Whether `text` calls or runs `name` as a whole word, as `call!(name; …)` or `name(…)` does.
fn mentions(text: &str, name: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(name).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + name.len()..].chars().next();
        before.is_none_or(|c| !word(c)) && matches!(after, Some(';' | '('))
    })
}

#[test]
fn every_export_has_a_test() {
    let lib = include_str!("lib.rs");
    let tests = include_str!("tests.rs");
    let lines: Vec<&str> = lib.lines().collect();
    let mut names = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if line.trim() == "#[unsafe(no_mangle)]" {
            let next = lines[index + 1];
            let rest = &next[next.find("fn ").expect("a fn") + "fn ".len()..];
            names.push(rest[..rest.find('(').expect("a (")].trim());
        }
    }
    assert!(names.len() >= 52, "{} exports scanned", names.len());
    let untested: Vec<&&str> = names.iter().filter(|name| !mentions(tests, name)).collect();
    assert!(untested.is_empty(), "exports with no test: {untested:?}");
    assert!(mentions("call!(reduce; a;)", "reduce") && !mentions("call!(run_reduce; a;)", "reduce"));
}
