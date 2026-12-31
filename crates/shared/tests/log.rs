//! The game log's lines (`src/log/`, #3108): events as sentences in both locales, through `apply` as a host
//! calls it. A line about a card the viewer may not read never names it (rule 7).

use jackioh_engine::catalog::registered_catalog;
use jackioh_engine::wire::PlayerView;
use jackioh_shared::face::data::{ZH_CN, find};
use jackioh_shared::face::{Language, Locale, Span};
use jackioh_shared::log::{LogAnswer, LogCall, LogLine, apply, apply_in};
use serde_json::{Value, json};

use crate::sentences::{INDONESIAN, SPANISH};

fn ready() {
    jackioh_cards::register_all();
}

fn name_of(def_id: &str) -> String {
    ready();
    registered_catalog().get(def_id).map_or_else(|| def_id.to_string(), |def| def.name.clone())
}

fn chinese_name_of(def_id: &str) -> String {
    ready();
    let call: jackioh_shared::face::FaceCall = serde_json::from_value(json!({
        "call": "card", "locale": "zh-CN", "source": { "defId": def_id, "radiant": false }
    }))
    .expect("a FaceCall");
    match jackioh_shared::face::apply(&call) {
        jackioh_shared::face::FaceAnswer::Face { face } => face.name,
        other => panic!("a face, got {other:?}"),
    }
}

// ---- a board to read the events on

fn side(player: &str, over: Value) -> Value {
    let mut side = json!({
        "player": player,
        "hero": { "health": 30, "armor": 0, "powers": [] },
        "modifiers": [],
        "mana": { "current": 4, "max": 4 },
        "hand": [],
        "libraryCount": 12,
        "graveyard": [], "exile": [], "resolving": [],
        "units": [null, null, null, null, null],
        "backrow": [null, null, null, null, null],
        "locks": { "units": [false, false, false, false, false], "backrow": [false, false, false, false, false] },
        "reserved": { "units": [false, false, false, false, false], "backrow": [false, false, false, false, false] },
        "fatigueCount": 0,
    });
    for (key, value) in over.as_object().expect("an object") {
        side[key] = value.clone();
    }
    side
}

fn unit(owner: &str, instance_id: &str, def_id: &str, over: Value) -> Value {
    let mut unit = json!({
        "instanceId": instance_id, "defId": def_id, "radiant": false, "cost": 3,
        "owner": owner, "controller": owner, "attack": 3, "maxHealth": 4, "health": 4,
        "keywords": [], "armor": 0, "position": "ATK", "counters": {}, "buried": 0, "canAct": true,
    });
    for (key, value) in over.as_object().expect("an object") {
        unit[key] = value.clone();
    }
    unit
}

fn view(you: Value, opponent: Value, events: Value) -> PlayerView {
    ready();
    serde_json::from_value(json!({
        "viewer": "p1", "turn": 3, "active": "p1", "phase": "main",
        "you": you, "opponent": opponent,
        "pending": null, "events": events, "result": null, "clockMs": null,
    }))
    .expect("a PlayerView")
}

fn bare(events: Value) -> PlayerView {
    view(side("p1", json!({})), side("p2", json!({ "hand": { "count": 4 } })), events)
}

fn board(events: Value) -> PlayerView {
    view(
        side("p1", json!({ "units": [unit("p1", "u1", "core-032", json!({})), null, null, null, null] })),
        side(
            "p2",
            json!({ "hand": { "count": 4 }, "units": [unit("p2", "e1", "core-008", json!({})), null, null, null, null] }),
        ),
        events,
    )
}

fn call(view: &PlayerView, locale: Locale) -> Vec<Option<LogLine>> {
    match apply(&LogCall::View { view: Box::new(view.clone()), locale, battlegrounds: false }) {
        LogAnswer::Lines { lines } => lines,
        other => panic!("lines, got {other:?}"),
    }
}

fn said(view: &PlayerView, locale: Locale) -> Vec<String> {
    call(view, locale).into_iter().flatten().map(|line| line.text.full).collect()
}

fn english(view: &PlayerView) -> Vec<String> {
    said(view, Locale::En)
}

fn cards(view: &PlayerView) -> Vec<(String, Option<String>)> {
    call(view, Locale::En)
        .into_iter()
        .flatten()
        .filter_map(|line| line.card)
        .map(|card| (card.def_id, card.instance_id))
        .collect()
}

// ---- redacted events

#[test]
fn a_hidden_card_that_was_buffed_is_not_given_a_size_and_a_public_buff_is_named_in_full() {
    let view = board(json!([
        { "type": "buffed", "instanceId": "hidden", "attack": 0, "health": 0 },
        { "type": "buffed", "instanceId": "u1", "attack": 2, "health": 1 },
    ]));
    let lines = english(&view);
    assert_eq!(lines[0], "A hidden card was buffed");
    assert_eq!(lines[1], format!("{} gained +2/+1", name_of("core-032")));
    assert!(!lines.join("\n").contains("+0/+0"));
}

#[test]
fn a_buff_that_lowers_a_units_stats_says_it_got_the_signed_change_with_a_real_minus() {
    let view = board(json!([
        { "type": "buffed", "instanceId": "u1", "attack": -5, "health": 0 },
        { "type": "buffed", "instanceId": "u1", "attack": -2, "health": -2 },
        { "type": "buffed", "instanceId": "u1", "attack": 2, "health": -1 },
        { "type": "buffed", "instanceId": "u1", "attack": 0, "health": -3 },
    ]));
    let lines = english(&view);
    let n = name_of("core-032");
    assert_eq!(
        lines,
        vec![
            format!("{n} got \u{2212}5/+0"),
            format!("{n} got \u{2212}2/\u{2212}2"),
            format!("{n} got +2/\u{2212}1"),
            format!("{n} got +0/\u{2212}3"),
        ]
    );
    let joined = lines.join("\n");
    assert!(!joined.contains("+-") && !joined.contains("+\u{2212}"));
}

#[test]
fn a_gain_still_reads_gained_with_plus_signs_and_a_hidden_buff_stays_hidden() {
    let view = board(json!([
        { "type": "buffed", "instanceId": "u1", "attack": 2, "health": 1 },
        { "type": "buffed", "instanceId": "u1", "attack": 0, "health": 3 },
        { "type": "buffed", "instanceId": "hidden", "attack": 0, "health": 0 },
    ]));
    let n = name_of("core-032");
    assert_eq!(
        english(&view),
        vec![
            format!("{n} gained +2/+1"),
            format!("{n} gained +0/+3"),
            "A hidden card was buffed".to_string(),
        ]
    );
}

#[test]
fn a_reader_of_chinese_reads_a_loss_in_chinese() {
    let view = board(json!([
        { "type": "buffed", "instanceId": "u1", "attack": -5, "health": 0 },
    ]));
    assert_eq!(
        said(&view, Locale::ZhCn),
        vec![format!("{}的属性变化：\u{2212}5/+0", chinese_name_of("core-032"))]
    );
}

#[test]
fn a_real_secure_system_sends_a_negative_buff_through_the_engine_to_the_log() {
    use jackioh_engine::PlayerId::P1;
    use jackioh_engine::testkit::scenario;

    ready();
    let mut s = scenario(json!({
        "seed": "r3865",
        "active": "p1",
        "p1": {
            "hand": ["stinkyscape-118"],
            "field": ["core-011"],
            "mana": 10,
            "library": ["core-005", "core-005", "core-005", "core-005"],
        },
        "p2": { "hand": ["core-005"], "library": ["core-005", "core-005", "core-005", "core-005"] },
    }));
    let unit = s.unit_at(P1, 1);
    let attack = s.stats(&unit).attack;
    assert!(attack > 0);

    s.play("stinkyscape-118", json!({}));

    let lines = english(&s.view(P1));
    assert!(lines.contains(&format!("{} got \u{2212}{attack}/+0", name_of("core-011"))), "{lines:?}");
    assert!(!lines.join("\n").contains("+-"));
}

#[test]
fn an_opponents_trap_the_viewer_may_not_read_fires_as_a_face_down_trap() {
    let view = bare(json!([
        { "type": "trapFired", "instanceId": "hidden", "defId": "hidden", "controller": "p2", "row": "backrow", "lane": 2 }
    ]));
    assert_eq!(english(&view), ["The opponent's face-down Trap fired"]);
    assert!(cards(&view).is_empty(), "the sentinel opens no card");
}

#[test]
fn a_card_set_face_down_reads_as_a_trap_with_the_cost_its_back_shows_while_it_stands_there() {
    let set = json!({ "type": "summoned", "player": "p2", "instanceId": "hidden", "defId": "hidden", "row": "backrow", "lane": 3 });
    let with_cost = view(
        side("p1", json!({})),
        side(
            "p2",
            json!({ "hand": { "count": 4 }, "backrow": [null, null, { "faceDown": true, "cost": 2 }, null, null] }),
        ),
        json!([set]),
    );
    assert_eq!(english(&with_cost), ["The opponent's backrow lane 3: a face-down Trap was set, (2) Cost"]);
    let gone = english(&bare(json!([set])));
    assert_eq!(gone, ["The opponent's backrow lane 3: a face-down Trap was set"]);
    assert!(!gone.join("\n").contains("hidden"));
}

#[test]
fn a_prompt_names_what_it_asks_for_and_a_number_a_cards_text_changed_names_its_key_in_words() {
    let view = board(json!([
        { "type": "promptOpened", "player": "p2", "choiceId": "c1", "kind": "pick" },
        { "type": "numberChanged", "instanceId": "u1", "defId": "core-032", "key": "drawLimit", "value": 2 },
        { "type": "numberChanged", "instanceId": "u1", "defId": "core-032", "key": "cost", "value": 1 },
        { "type": "promptOpened", "player": "p2", "choiceId": "c2", "kind": "market" },
        { "type": "promptOpened", "player": "p2", "choiceId": "c3", "kind": "craft" },
        { "type": "promptOpened", "player": "p2" },
    ]));
    let text = english(&view).join("\n");
    assert!(text.contains("must choose cards to take"));
    assert!(text.contains("draw limit became 2"));
    assert!(text.contains("now costs (1)"));
    assert!(text.contains("must choose a deal at the night market"));
    assert!(text.contains("Opponent must choose a card to craft"));
    assert!(english(&view).contains(&"Opponent must choose".to_string()));
    assert!(!text.contains("(pick)") && !text.contains("drawLimit") && !text.contains("(market)"));
}

#[test]
fn a_unit_that_has_left_the_board_is_named_from_the_windows_own_public_events_and_an_id_is_never_printed() {
    let view = bare(json!([
        { "type": "summoned", "player": "p2", "instanceId": "c46", "defId": "core-002", "row": "units", "lane": 1 },
        { "type": "attackDeclared", "attackerId": "c46", "targetId": "hero-p1", "forced": false },
        { "type": "damage", "sourceId": "c46", "targetId": "c46", "amount": 12, "combat": true },
        { "type": "attackDeclared", "attackerId": "c99", "targetId": "c98", "forced": false },
    ]));
    let name = name_of("core-002");
    let lines = english(&view);
    assert_eq!(lines[1], format!("{name} attacked your hero"));
    assert_eq!(lines[2], format!("{name} took 12 damage in combat"));
    assert_eq!(lines[3], "A Unit attacked a Unit");
    assert!(!lines.join("\n").contains("c46") && !lines.join("\n").contains("c99"));
    assert_eq!(
        cards(&view),
        [
            ("core-002".to_string(), Some("c46".to_string())),
            ("core-002".to_string(), Some("c46".to_string())),
            ("core-002".to_string(), Some("c46".to_string())),
        ]
    );
}

/// R10100000: a badge's label is a sentence its card finished, with a name or a number in it, so the log looks it up
/// whole: no line holds a Chinese frame around an English badge.
#[test]
fn r10100000_a_badge_in_the_log_reads_whole_in_the_readers_language() {
    let mut you = side("p1", json!({}));
    you["modifiers"] = json!([
        { "id": "m1", "label": "Next Spell gains Echo +1" },
        { "id": "m2", "label": "Add 5 random Fruits to your hand, which cost (0)" },
    ]);
    let changed =
        |id: &str| json!({ "type": "modifierChanged", "player": "p1", "modifierId": id, "added": true });
    let view = view(you, side("p2", json!({})), json!([changed("m1"), changed("m2")]));
    assert_eq!(
        said(&view, Locale::ZhCn),
        [
            "你获得了\"下一个法术获得回响+1\"",
            "你获得了\"将5张随机水果牌置入你的手牌，它们的法力值消耗为(0)\""
        ]
    );
    for (locale, file, want) in [
        (
            Locale::Es,
            SPANISH,
            ["El próximo Hechizo gana Eco +1", "Añade 5 Frutas al azar a tu mano, que cuestan (0)"],
        ),
        (
            Locale::Id,
            INDONESIAN,
            ["Sihir berikutnya mendapatkan Gema +1", "Tambahkan 5 Buah acak ke tanganmu, berbiaya (0)"],
        ),
    ] {
        let language = Language::parse(file).expect("a language");
        let call = LogCall::View { view: Box::new(view.clone()), locale, battlegrounds: false };
        let LogAnswer::Lines { lines } = apply_in(&call, Some(&language)) else { panic!("not lines") };
        let read: Vec<String> = lines.into_iter().flatten().map(|line| line.text.full).collect();
        for (line, want) in read.iter().zip(want) {
            assert!(line.contains(want), "{line}");
            assert!(!line.contains("gained"), "{line}");
        }
        assert_eq!(read.len(), want.len());
    }
}

#[test]
fn mana_and_summons_are_in_words_a_modifier_prints_its_label_and_finished_resolving_is_left_out() {
    let mut you = side("p1", json!({}));
    you["modifiers"] = json!([{ "id": "m1", "label": "Next Spell gains Echo +1" }]);
    let view = view(
        you,
        side("p2", json!({ "hand": { "count": 4 } })),
        json!([
            { "type": "manaChanged", "player": "p1", "current": 2, "max": 2 },
            { "type": "summoned", "player": "p1", "instanceId": "x1", "defId": "core-015", "row": "units", "lane": 1 },
            { "type": "cardResolved", "player": "p1", "instanceId": "x1", "defId": "core-015", "permanent": true, "costPaid": 1 },
            { "type": "modifierChanged", "player": "p1", "modifierId": "m1", "added": true },
            { "type": "modifierChanged", "player": "p2", "modifierId": "m-gone", "added": false },
        ]),
    );
    let lines = english(&view);
    assert_eq!(lines.len(), 4);
    assert_eq!(lines[0], "You have 2/2 mana");
    assert_eq!(lines[1], format!("{} entered your lane 1", name_of("core-015")));
    assert_eq!(lines[2], "You gained \"Next Spell gains Echo +1\"");
    assert_eq!(lines[3], "Opponent lost an effect");
    let all = call(&view, Locale::En);
    assert_eq!(all.len(), 5);
    assert!(all[2].is_none());
}

#[test]
fn a_curve_reads_as_drawn_across_the_board_and_as_the_equation_its_cells_make() {
    let view = bare(json!([
        { "type": "curveDrawn", "player": "p1", "cells": [{ "player": "p2", "row": "units", "lane": 3 }] },
        { "type": "curveDrawn", "player": "p2", "cells": [] },
        { "type": "curveDrawn", "player": "p1", "cells": [
            { "player": "p1", "row": "backrow", "lane": 1 },
            { "player": "p2", "row": "units", "lane": 2 },
            { "player": "p2", "row": "backrow", "lane": 3 },
            { "player": "p2", "row": "backrow", "lane": 4 },
            { "player": "p2", "row": "units", "lane": 5 },
        ] },
        { "type": "curveDrawn", "player": "p2", "cells": [
            { "player": "p2", "row": "backrow", "lane": 1 },
            { "player": "p1", "row": "units", "lane": 2 },
            { "player": "p1", "row": "backrow", "lane": 3 },
            { "player": "p1", "row": "backrow", "lane": 4 },
            { "player": "p1", "row": "units", "lane": 5 },
        ] },
        { "type": "curveDrawn", "player": "p1", "cells": [
            { "player": "p1", "row": "units", "lane": 2 },
            { "player": "p2", "row": "units", "lane": 2 },
        ] },
    ]));
    assert_eq!(
        english(&view),
        [
            "You drew the curve y = 2 across the board",
            "Opponent drew a curve across the board",
            "You drew the curve y = −¹⁄₂x² + ⁵⁄₂x across the board",
            "Opponent drew the curve y = −¹⁄₂x² + ⁵⁄₂x across the board",
            "You drew a curve across the board",
        ]
    );
}

#[test]
fn a_starscape_travel_reads_as_the_node_its_players_map_reaches() {
    let view = bare(json!([
        { "type": "starscapeTravelled", "player": "p1", "node": 3, "reward": "heal" },
        { "type": "starscapeTravelled", "player": "p2", "node": 20, "reward": "edge" },
    ]));
    assert_eq!(
        english(&view),
        ["Your starscape map reaches node 3", "The opponent's starscape map reaches node 20"]
    );
}

#[test]
fn the_game_ends_in_words_and_a_kept_secret_names_no_choice_until_it_is_revealed() {
    let ended = bare(json!([{ "type": "gameOver", "winner": "p2", "reason": "concede" }]));
    assert_eq!(english(&ended), ["Opponent won. You conceded."]);
    assert_eq!(
        english(&bare(json!([{ "type": "gameOver", "winner": "draw", "reason": "turn-cap" }]))),
        ["Draw. The turn limit was reached."]
    );
    // Two fleers draw; the other player's flight is a draw for the viewer (R1843004).
    assert_eq!(
        english(&bare(json!([
            { "type": "gameOver", "winner": "draw", "reason": "fled" },
            { "type": "gameOver", "winner": "p2", "reason": "fled" },
            { "type": "gameOver", "winner": "p1", "reason": "fled-decisive" },
        ]))),
        [
            "Draw. Both players escaped the universe.",
            "Opponent won. Your opponent escaped the universe. You draw.",
            "You won. You escaped the universe and left your opponent behind.",
        ]
    );
    let secrets = bare(json!([
        { "type": "secretChosen", "player": "p1", "secretId": "secret-1" },
        { "type": "secretRevealed", "player": "p1", "secretId": "secret-1", "choice": "greed" },
        { "type": "predicted", "player": "p2", "secretId": "secret-1", "guess": "attack", "outcome": "won" },
    ]));
    let lines = english(&secrets);
    assert_eq!(
        lines,
        ["You kept a secret", "Your secret was Greed", "Opponent guessed Attack: the reward is canceled"]
    );
    assert!(!lines.join("\n").contains("greed"));
}

// ---- the card a line opens

#[test]
fn a_line_about_a_card_names_it_in_the_reader_and_says_which_card_it_opens() {
    let view = bare(json!([
        { "type": "cardPlayed", "player": "p2", "instanceId": "c7", "defId": "core-032", "costPaid": 2 }
    ]));
    let line = call(&view, Locale::En).into_iter().next().flatten().expect("a line");
    assert_eq!(line.event, "cardPlayed");
    assert_eq!(line.text.full, format!("Opponent played {} for 2", name_of("core-032")));
    let card = line.card.expect("the card played");
    assert_eq!(
        (card.def_id.as_str(), card.radiant, card.instance_id.as_deref()),
        ("core-032", false, Some("c7"))
    );
}

#[test]
fn a_line_that_names_no_card_opens_none_the_sentinel_a_hero_a_draw_a_mana_change() {
    let view = bare(json!([
        { "type": "cardPlayed", "player": "p2", "instanceId": "hidden", "defId": "hidden", "costPaid": 1 },
        { "type": "summoned", "player": "p2", "instanceId": "hidden", "defId": "hidden", "row": "backrow", "lane": 3 },
        { "type": "damage", "sourceId": null, "targetId": "hero-p1", "amount": 3, "combat": false },
        { "type": "drawn", "player": "p1", "instanceId": "c1", "defId": "core-011" },
        { "type": "manaChanged", "player": "p1", "current": 2, "max": 2 },
        { "type": "trapFired", "instanceId": "hidden", "defId": "hidden", "controller": "p2", "row": "backrow", "lane": 2 },
    ]));
    assert!(cards(&view).is_empty());
    let all = serde_json::to_string(&call(&view, Locale::En)).expect("JSON");
    assert!(!all.contains("core-0"), "{all}");
}

#[test]
fn a_line_about_a_radiant_card_opens_its_radiant_face_and_a_radiant_set_says_so() {
    let view = view(
        side(
            "p1",
            json!({ "units": [unit("p1", "u1", "core-011", json!({ "radiant": true })), null, null, null, null] }),
        ),
        side("p2", json!({ "hand": { "count": 4 } })),
        json!([
            { "type": "buffed", "instanceId": "u1", "attack": 1, "health": 1 },
            { "type": "radiantSet", "instanceId": "c5", "defId": "core-005", "zone": { "z": "graveyard", "player": "p1" } },
            { "type": "deradianted", "instanceId": "u1", "defId": "core-011", "zone": { "z": "field", "player": "p1", "row": "units", "lane": 1 } },
        ]),
    );
    let lines: Vec<LogLine> = call(&view, Locale::En).into_iter().flatten().collect();
    let radiant: Vec<bool> =
        lines.iter().map(|line| line.card.as_ref().is_some_and(|card| card.radiant)).collect();
    assert_eq!(radiant, [true, true, false]);
    assert_eq!(lines[1].text.full, format!("{} became Radiant", name_of("core-005")));
}

// ---- the reader's language

#[test]
fn a_reader_of_chinese_reads_the_lines_in_chinese_with_every_card_from_the_chinese_table() {
    let view = board(json!([
        { "type": "drawn", "player": "p1", "instanceId": "c1", "defId": "core-011" },
        { "type": "cardPlayed", "player": "p2", "instanceId": "c7", "defId": "core-032", "costPaid": 2 },
        { "type": "turnStarted", "player": "p1", "turn": 3 },
        { "type": "damage", "sourceId": null, "targetId": "hero-p1", "amount": 3, "combat": true },
    ]));
    let zh = said(&view, Locale::ZhCn);
    assert_eq!(zh[0], "你抽了一张牌");
    assert_eq!(zh[1], format!("对手打出了{}，花费2", chinese_name_of("core-032")));
    assert_eq!(zh[2], "第3回合：你");
    assert_eq!(zh[3], "你的英雄在战斗中受到了3点伤害");
}

#[test]
fn r9596000_a_line_reads_in_one_language_whole() {
    let view = board(json!([
        { "type": "drawn", "player": "p1", "instanceId": "c1", "defId": "core-011" },
        { "type": "drawn", "player": "p2", "instanceId": "card-hidden", "defId": "card-hidden" },
        { "type": "damage", "sourceId": null, "targetId": "u1", "amount": 3, "combat": true },
        { "type": "damage", "sourceId": null, "targetId": "hero-p1", "amount": 3, "combat": true },
    ]));
    let file = json!({
        "locale": "es",
        "sentences": {
            "{seat} drew a card": "{seat} robó una carta",
            "{target} took {amount} damage in combat": "{target} recibió {amount} de daño en combate",
            "Opponent": "Rival"
        },
        "cards": { "core-032": { "name": "Nombre" } }
    });
    let language = Language::parse(&file.to_string()).expect("a language");
    let call = LogCall::View { view: Box::new(view.clone()), locale: Locale::Es, battlegrounds: false };
    let LogAnswer::Lines { lines } = apply_in(&call, Some(&language)) else { panic!("not lines") };
    let read: Vec<String> = lines.into_iter().flatten().map(|line| line.text.full).collect();
    let english = said(&view, Locale::En);
    assert_eq!(read[0], english[0], "no words for `You`");
    assert_eq!(read[1], "Rival robó una carta");
    assert_eq!(read[2], "Nombre recibió 3 de daño en combate");
    assert_eq!(read[3], english[3], "no words for `your hero`");
}

/// The line opens with a capital by the language's own letters; its words elsewhere, and a card's name, stay as written.
#[test]
fn r9596000_a_line_opens_with_a_capital_of_the_readers_language() {
    let view = board(json!([
        { "type": "damage", "sourceId": null, "targetId": "hero-p1", "amount": 3, "combat": true },
        { "type": "healthSet", "player": "p1", "health": 5 },
        { "type": "damage", "sourceId": null, "targetId": "u1", "amount": 3, "combat": true },
        { "type": "damage", "sourceId": "u1", "targetId": "hero-p1", "amount": 3, "combat": false },
    ]));
    let read = |tag: &str, hero: &str, your: &str| -> Vec<String> {
        let file = json!({
            "locale": tag,
            "sentences": {
                "your hero": hero,
                "your": your,
                "{target} took {amount} damage in combat": "{target}: {amount}",
                "{source} dealt {amount} damage to {target}": "{source} > {target}: {amount}",
                "{whose} hero's Health was set to {health}": "la vida de {whose} es {health}"
            },
            "cards": { "core-032": { "name": "iKedi" } }
        });
        let language = Language::parse(&file.to_string()).expect("a language");
        let locale = serde_json::from_value(json!(tag)).expect("a locale");
        let call = LogCall::View { view: Box::new(view.clone()), locale, battlegrounds: false };
        let LogAnswer::Lines { lines } = apply_in(&call, Some(&language)) else { panic!("not lines") };
        lines.into_iter().flatten().map(|line| line.text.full).collect()
    };
    assert_eq!(
        read("es", "tu héroe", "a ti"),
        ["Tu héroe: 3", "La vida de a ti es 5", "iKedi: 3", "iKedi > tu héroe: 3"]
    );
    assert_eq!(read("tr", "ihtiyar", "senin")[0], "İhtiyar: 3");
    assert_eq!(read("vi", "đại", "của")[0], "Đại: 3");
    assert_eq!(said(&view, Locale::En)[0], "Your hero took 3 damage in combat");
}

#[test]
fn a_card_the_view_shows_in_chinese_is_named_in_chinese_whichever_field_the_event_names_it_by() {
    let chinese = chinese_name_of("meditative-023");
    let view = view(
        side(
            "p1",
            json!({ "units": [unit("p1", "u5", "meditative-023", json!({ "chinese": true })), null, null, null, null] }),
        ),
        side("p2", json!({ "hand": { "count": 4 } })),
        json!([
            { "type": "buffed", "instanceId": "u5", "attack": 2, "health": 2 },
            { "type": "upgraded", "instanceId": "u5", "defId": "meditative-023", "change": { "kind": "stats", "attack": 1, "health": 1 } },
            { "type": "destroyed", "instanceId": "u5", "defId": "meditative-023", "owner": "p1", "controller": "p1", "attack": 3, "maxHealth": 5, "killerId": null },
            { "type": "translated", "instanceId": "u5" },
        ]),
    );
    assert_ne!(chinese, name_of("meditative-023"));
    assert_eq!(
        english(&view),
        [
            format!("{chinese} gained +2/+2"),
            format!("{chinese} was buffed"),
            format!("{chinese} was destroyed")
        ]
    );
}

// ---- the lines of the Meditative play-through (#552) and the later sets

#[test]
fn a_nerf_a_buff_and_a_changed_number_on_a_card_the_viewer_may_not_read_open_with_a_capital() {
    let view = bare(json!([
        { "type": "degraded", "instanceId": "hidden", "defId": "hidden", "change": { "kind": "none" } },
        { "type": "upgraded", "instanceId": "hidden", "defId": "hidden", "change": { "kind": "none" } },
        { "type": "numberChanged", "instanceId": "hidden", "defId": "hidden", "key": "hidden", "value": 0 },
        { "type": "crumbled", "instanceId": "hidden", "defId": "hidden", "owner": "p2", "zone": "field" },
    ]));
    assert_eq!(
        english(&view),
        ["A card was nerfed", "A card was buffed", "A card changed", "A card crumbled"]
    );
}

#[test]
fn a_hidden_card_turned_into_another_hidden_card_says_only_that_it_was_transformed() {
    let view = bare(json!([
        { "type": "transformed", "instanceId": "hidden", "fromDefId": "hidden", "toDefId": "hidden", "newInstanceId": "hidden" },
        { "type": "transformed", "instanceId": "c1", "fromDefId": "meditative-037", "toDefId": "core-005", "newInstanceId": "c2" },
    ]));
    assert_eq!(
        english(&view),
        [
            "A hidden card was transformed".to_string(),
            format!("{} became {}", name_of("meditative-037"), name_of("core-005")),
        ]
    );
}

#[test]
fn a_line_that_opens_on_the_viewers_own_seat_opens_with_a_capital() {
    let view = bare(json!([
        { "type": "locked", "player": "p1", "row": "units", "lane": 2 },
        { "type": "unlocked", "player": "p1", "row": "backrow", "lane": 1 },
        { "type": "trapFired", "instanceId": "c1", "defId": "core-005", "controller": "p1", "row": "backrow", "lane": 1 },
        { "type": "healthSet", "player": "p1", "health": 10, "sourceId": null },
        { "type": "trapFired", "instanceId": "c1", "defId": "core-018", "controller": "p1", "row": "backrow", "lane": 1 },
        { "type": "trapFired", "instanceId": "c1", "defId": "core-018", "controller": "p1", "row": "backrow", "lane": 1, "again": true },
        { "type": "trapFired", "instanceId": "c9", "defId": "classic-005", "controller": "p2", "row": "backrow", "lane": 3, "again": true },
        { "type": "trapFired", "instanceId": "b41", "defId": "core-041", "controller": "p2", "row": "backrow", "lane": 2 },
    ]));
    assert_eq!(
        english(&view),
        [
            "Your lane 2 was locked".to_string(),
            "Your backrow lane 1 was unlocked".to_string(),
            format!("Your Trap {} fired", name_of("core-005")),
            "Your hero's Health was set to 10".to_string(),
            format!("Your Trap {} fired", name_of("core-018")),
            format!("Your {} triggered", name_of("core-018")),
            format!("The opponent's {} triggered", name_of("classic-005")),
            format!("The opponent's Trap {} fired", name_of("core-041")),
        ]
    );
}

#[test]
fn a_permanent_held_beneath_a_card_names_the_card_taken_and_the_card_it_is_held_beneath() {
    let view = view(
        side(
            "p1",
            json!({ "backrow": [{
                "faceDown": false, "instanceId": "b1", "defId": "core-020", "radiant": false, "cost": 1, "type": "Trap",
                "owner": "p1", "controller": "p1", "buried": 0, "counters": {}
            }, null, null, null, null] }),
        ),
        side(
            "p2",
            json!({ "hand": { "count": 4 }, "units": [unit("p2", "e1", "core-008", json!({})), null, null, null, null] }),
        ),
        json!([{ "type": "held", "player": "p2", "instanceId": "e1", "defId": "core-008", "holderId": "b1" }]),
    );
    assert_eq!(english(&view), [format!("{} is held beneath {}", name_of("core-008"), name_of("core-020"))]);
}

#[test]
fn the_starship_fuse_line_counts_one_piece_as_a_piece_and_more_as_pieces() {
    let fused = |pieces: u32| {
        english(&bare(json!([
            { "type": "starshipFused", "player": "p1", "instanceId": "u1", "pieceId": "u2", "defId": "core-008", "pieces": pieces }
        ])))
        .remove(0)
    };
    assert!(fused(1).ends_with("Dormant Starship (1 piece)"));
    assert!(fused(3).ends_with("Dormant Starship (3 pieces)"));
}

#[test]
fn turn_lines_name_the_seat_and_an_extra_turn_says_so() {
    let view = bare(json!([
        { "type": "turnStarted", "player": "p1", "turn": 3 },
        { "type": "turnStarted", "player": "p1", "turn": 4, "extra": true },
        { "type": "turnEnded", "player": "p2", "turn": 4, "unspentMana": 2 },
        { "type": "turnAutoEnded", "player": "p2", "turn": 4 },
        { "type": "rolledBack", "player": "p1", "turnsAgo": 1, "sides": ["p1"] },
        { "type": "rolledBack", "player": "p1", "turnsAgo": 2, "sides": ["p1"] },
    ]));
    assert_eq!(
        english(&view),
        [
            "Turn 3: You",
            "Turn 4: You (extra turn)",
            "Opponent ended turn 4 with 2 mana unspent",
            "Opponent had no moves left, so turn 4 ended",
            "The board went back 1 turn",
            "The board went back 2 turns",
        ]
    );
}

// ---- R3045000: a fused Dormant Starship is named for its hull

/// `other` fused into `kept`, which stays itself, shaped as the engine's Fuse builds one (R77, R179, R9157000).
fn fused_into(kept: &Value, other: &Value, n: u32) -> Value {
    let spelled = |def: &Value| {
        let id = def["id"].as_str().expect("an id");
        if def.get("ingredients").is_some() { format!("({id})") } else { id.to_string() }
    };
    let id = format!("t-{n}:{}+{}!", spelled(other), spelled(kept));
    let mut def = kept.clone();
    def["id"] = json!(id);
    def["index"] = json!(id);
    def["ingredients"] = json!([{ "defId": other["id"] }, { "defId": kept["id"], "kept": true }]);
    def
}

fn catalog_def(def_id: &str) -> Value {
    ready();
    serde_json::to_value(registered_catalog().get(def_id).expect("a catalog card")).expect("JSON")
}

/// A view carrying the definitions its cards name (R243).
fn with_defs(defs: &[&Value], events: Value) -> PlayerView {
    ready();
    let defs: serde_json::Map<String, Value> =
        defs.iter().map(|def| (def["id"].as_str().expect("an id").to_string(), (*def).clone())).collect();
    serde_json::from_value(json!({
        "viewer": "p1", "turn": 3, "active": "p1", "phase": "main",
        "you": side("p1", json!({})), "opponent": side("p2", json!({ "hand": { "count": 4 } })),
        "pending": null, "events": events, "result": null, "clockMs": null, "defs": defs,
    }))
    .expect("a PlayerView")
}

const HULL: &str = "stinkyscape-t-dormant-starship";

fn fused_event(def: &Value) -> Value {
    json!({ "type": "fused", "instanceIds": ["u1", "u2"], "resultInstanceId": "u1", "defId": def["id"] })
}

#[test]
fn r3045000_the_fused_line_names_the_dormant_starship_not_its_pieces() {
    let once = fused_into(&catalog_def(HULL), &catalog_def("stinkyscape-062"), 1);
    let twice = fused_into(&once, &catalog_def("stinkyscape-050"), 2);
    let view = with_defs(&[&twice], json!([fused_event(&once), fused_event(&twice)]));
    let view_once = with_defs(&[&once], json!([fused_event(&once)]));
    assert_eq!(english(&view_once), ["1 card fused into Dormant Starship"]);
    assert_eq!(english(&view)[1], "1 card fused into Dormant Starship");
    let lines: Vec<LogLine> = call(&view, Locale::En).into_iter().flatten().collect();
    assert_eq!(
        lines[1].card.as_ref().map(|card| card.def_id.clone()),
        twice["id"].as_str().map(str::to_string)
    );
}

#[test]
fn r3045000_a_card_named_by_its_definition_alone_is_the_hull_too() {
    let once = fused_into(&catalog_def(HULL), &catalog_def("stinkyscape-062"), 1);
    let view = with_defs(
        &[&once],
        json!([
            { "type": "cardPlayed", "player": "p2", "instanceId": "e1", "defId": once["id"], "costPaid": 0 },
            { "type": "destroyed", "instanceId": "e1", "defId": once["id"], "owner": "p2", "controller": "p2", "attack": 0, "maxHealth": 3, "killerId": null },
        ]),
    );
    let lines = english(&view);
    assert_eq!(lines[0], "Opponent played Dormant Starship for 0");
    assert_eq!(lines[1], "Dormant Starship was destroyed");
    assert!(!lines.join("\n").contains("Miner mk1"));
}

/// R9157000, R9157001: the line counts the cards that went in, never the kept one, and names a card fused
/// together as the token it is.
#[test]
fn r9157001_the_fused_line_names_a_fused_token_and_counts_every_card_in_it() {
    let mut both = catalog_def("core-011");
    both["id"] = json!("t-3:core-011+core-020");
    both["name"] = json!("Fused Unit");
    both["ingredients"] = json!([{ "defId": "core-011" }, { "defId": "core-020" }]);
    let view = with_defs(&[&both], json!([fused_event(&both)]));
    assert_eq!(english(&view), ["2 cards fused into Fused Unit"]);
}

/// R5050000: a unit holding gear is named for the card it was equipped into, as its face is.
#[test]
fn r5050000_a_unit_holding_gear_is_named_for_its_host() {
    let equipped = fused_into(&catalog_def("core-020"), &catalog_def("stinkyscape-050"), 4);
    let view = with_defs(&[&equipped], json!([fused_event(&equipped)]));
    assert_eq!(english(&view), [format!("1 card fused into {}", name_of("core-020"))]);
}

#[test]
fn r3045000_a_reader_of_chinese_reads_the_hulls_chinese_name() {
    let once = fused_into(&catalog_def(HULL), &catalog_def("stinkyscape-062"), 1);
    let twice = fused_into(&once, &catalog_def("stinkyscape-050"), 2);
    let hull = chinese_name_of(HULL);
    assert_ne!(hull, "Dormant Starship");
    for fused in [&once, &twice] {
        let view = with_defs(&[fused], json!([fused_event(fused)]));
        let zh = said(&view, Locale::ZhCn).remove(0);
        assert!(zh.contains(&hull), "{zh}");
        assert!(!zh.contains('+'), "{zh}");
    }
}

// ---- #2252: a play names what it aimed at, and a hit off combat what dealt it

const SPELL: &str = "core-044";

fn announce(targets: Value, over: Value) -> Value {
    let mut event = json!({
        "type": "cardAnnounced", "player": "p2", "instanceId": "s1", "defId": SPELL, "cardType": "Spell",
        "costPaid": 1, "targets": targets,
    });
    for (key, value) in over.as_object().expect("an object") {
        event[key] = value.clone();
    }
    event
}

fn play(over: Value) -> Value {
    let mut event =
        json!({ "type": "cardPlayed", "player": "p2", "instanceId": "s1", "defId": SPELL, "costPaid": 1 });
    for (key, value) in over.as_object().expect("an object") {
        event[key] = value.clone();
    }
    event
}

fn hit(over: Value) -> Value {
    let mut event =
        json!({ "type": "damage", "sourceId": "s1", "targetId": "u1", "amount": 4, "combat": false });
    for (key, value) in over.as_object().expect("an object") {
        event[key] = value.clone();
    }
    event
}

#[test]
fn a_spell_played_at_an_enemy_unit_logs_one_play_line_naming_it_and_its_hit_names_the_spell() {
    let panther = name_of("core-032");
    let spell = name_of(SPELL);
    let view = board(json!([announce(json!(["u1"]), json!({})), play(json!({})), hit(json!({}))]));
    assert_eq!(
        english(&view),
        [
            format!("Opponent played {spell} for 1, aiming at {panther}"),
            format!("{spell} dealt 4 damage to {panther}"),
        ]
    );
    assert_eq!(cards(&view).into_iter().map(|(def_id, _)| def_id).collect::<Vec<_>>(), [SPELL, "core-032"]);
}

#[test]
fn a_play_names_each_target_the_viewer_may_read_a_hero_among_them_joined_as_the_readers_list() {
    let view = board(json!([
        announce(json!(["e1", "hero-p2", "hidden"]), json!({ "player": "p1", "instanceId": "s2" })),
        play(json!({ "player": "p1", "instanceId": "s2" })),
    ]));
    let vanilla = name_of("core-008");
    assert_eq!(
        english(&view),
        [format!("You played {} for 1, aiming at {vanilla}; the opponent's hero", name_of(SPELL))]
    );
    let zh = said(&view, Locale::ZhCn);
    assert!(zh[0].contains('；'), "{zh:?}");
}

#[test]
fn a_face_down_set_a_play_with_no_targets_and_targets_the_view_hid_log_as_they_did() {
    let spell = name_of(SPELL);
    let view = board(json!([
        announce(
            json!(["hidden"]),
            json!({ "instanceId": "hidden", "defId": "hidden", "cardType": "Trap", "costPaid": 2, "row": "backrow", "lane": 3, "faceDown": true })
        ),
        play(json!({ "instanceId": "hidden", "defId": "hidden", "costPaid": 2 })),
        announce(
            json!(["e1"]),
            json!({ "player": "p1", "instanceId": "t1", "defId": "core-041", "cardType": "Trap", "row": "backrow", "lane": 1, "faceDown": true })
        ),
        play(json!({ "player": "p1", "instanceId": "t1", "defId": "core-041" })),
        announce(json!([]), json!({ "instanceId": "s3" })),
        play(json!({ "instanceId": "s3" })),
        announce(json!(["hidden"]), json!({ "instanceId": "s4" })),
        play(json!({ "instanceId": "s4" })),
        announce(json!(["c99"]), json!({ "instanceId": "s5" })),
        play(json!({ "instanceId": "s5" })),
    ]));
    assert_eq!(
        english(&view),
        [
            "Opponent played a hidden card for 2".to_string(),
            format!("You played {} for 1", name_of("core-041")),
            format!("Opponent played {spell} for 1"),
            format!("Opponent played {spell} for 1"),
            format!("Opponent played {spell} for 1"),
        ]
    );
}

#[test]
fn a_hit_names_its_source_off_combat_only_and_only_where_the_view_names_it() {
    let panther = name_of("core-032");
    let vanilla = name_of("core-008");
    let absorbed = |over: Value| {
        let mut event = json!({ "type": "damageAbsorbed", "sourceId": "e1", "targetId": "u1", "absorbed": 3, "combat": false });
        for (key, value) in over.as_object().expect("an object") {
            event[key] = value.clone();
        }
        event
    };
    let view = board(json!([
        hit(json!({ "sourceId": "e1", "amount": 3, "combat": true })),
        hit(json!({ "sourceId": "hidden", "amount": 2 })),
        hit(json!({ "sourceId": null, "targetId": "hero-p1", "amount": 3 })),
        hit(json!({ "sourceId": "c99", "amount": 1 })),
        hit(json!({ "sourceId": "e1", "amount": 1, "absorbed": 2 })),
        hit(json!({ "sourceId": "hero-p2", "targetId": "hero-p1", "amount": 2 })),
        absorbed(json!({})),
        absorbed(json!({ "combat": true })),
        absorbed(json!({ "sourceId": "hidden" })),
        hit(json!({ "sourceId": null, "amount": 2, "combat": true, "absorbed": 1 })),
    ]));
    assert_eq!(
        english(&view),
        [
            format!("{panther} took 3 damage in combat"),
            format!("{panther} took 2 damage"),
            "Your hero took 3 damage".to_string(),
            format!("{panther} took 1 damage"),
            format!("{vanilla} dealt 1 damage to {panther}, 2 absorbed by Armor"),
            "The opponent's hero dealt 2 damage to your hero".to_string(),
            format!("{panther}'s Armor absorbed 3 damage from {vanilla}"),
            format!("{panther}'s Armor absorbed 3 damage in combat"),
            format!("{panther}'s Armor absorbed 3 damage"),
            format!("{panther} took 2 damage in combat, 1 absorbed by Armor"),
        ]
    );
}

/// R5045000: a pool's soak names the pool's card first, then amount, target and source, in both languages.
#[test]
fn r5045000_a_pools_soak_names_the_pool_card_the_target_and_the_source() {
    let panther = name_of("core-032");
    let vanilla = name_of("core-008");
    let soak = |over: Value| {
        let mut event = json!({ "type": "damageNullified", "instanceId": "u1", "sourceId": "e1", "targetId": "hero-p1", "amount": 4, "combat": false });
        for (key, value) in over.as_object().expect("an object") {
            event[key] = value.clone();
        }
        event
    };
    let view = board(json!([
        soak(json!({})),
        soak(json!({ "targetId": "u1", "amount": 3, "combat": true })),
        soak(json!({ "sourceId": "hidden", "amount": 1 })),
        soak(json!({ "sourceId": null, "amount": 1 })),
    ]));
    assert_eq!(
        english(&view),
        [
            format!("{panther} nullified 4 damage to your hero from {vanilla}"),
            format!("{panther} nullified 3 damage to {panther} in combat"),
            format!("{panther} nullified 1 damage to your hero"),
            format!("{panther} nullified 1 damage to your hero"),
        ]
    );
    assert_eq!(cards(&view)[0], ("core-032".to_string(), Some("u1".to_string())));
    let (zh_panther, zh_vanilla) = (chinese_name_of("core-032"), chinese_name_of("core-008"));
    assert_eq!(
        said(&view, Locale::ZhCn)[..2],
        [
            format!("{zh_panther}抵消了来自{zh_vanilla}对你的英雄的4点伤害"),
            format!("{zh_panther}抵消了{zh_panther}在战斗中受到的3点伤害"),
        ]
    );
}

#[test]
fn r3857000_an_armor_gain_names_the_heros_side() {
    let view = bare(json!([
        { "type": "armorGained", "player": "p1", "amount": 2, "armor": 2 },
        { "type": "armorGained", "player": "p2", "amount": 3, "armor": 5 },
    ]));
    assert_eq!(
        english(&view),
        ["Your hero gained 2 Armor".to_string(), "The opponent's hero gained 3 Armor".to_string(),]
    );
    assert_eq!(
        said(&view, Locale::ZhCn),
        ["你的英雄获得了2点护甲".to_string(), "对手的英雄获得了3点护甲".to_string()]
    );
}

/// R5183000: a wear of a hero's Armor names the hero by its side and the Armor left, in both languages.
#[test]
fn r5183000_an_armor_wear_names_the_heros_side_and_what_is_left() {
    let view = bare(json!([
        { "type": "armorWorn", "player": "p1", "armor": 2 },
        { "type": "armorWorn", "player": "p2", "armor": 0 },
    ]));
    assert_eq!(
        english(&view),
        [
            "Your hero's Armor wore down to 2".to_string(),
            "The opponent's hero's Armor wore down to 0".to_string(),
        ]
    );
    assert_eq!(
        said(&view, Locale::ZhCn),
        ["你的英雄的护甲磨损至2点".to_string(), "对手的英雄的护甲磨损至0点".to_string()]
    );
}

/// R3925000: the loop cap's line names the side whose interaction it stopped, in both languages.
#[test]
fn r3925000_a_capped_loop_names_its_side() {
    let view = bare(json!([
        { "type": "loopCapped", "player": "p1" },
        { "type": "loopCapped", "player": "p2" },
    ]));
    assert_eq!(
        english(&view),
        [
            "Your chain of effects was stopped at the loop cap".to_string(),
            "The opponent's chain of effects was stopped at the loop cap".to_string(),
        ]
    );
    assert_eq!(
        said(&view, Locale::ZhCn),
        ["你的连锁效果在循环上限处停止了".to_string(), "对手的连锁效果在循环上限处停止了".to_string()]
    );
}

fn keywords(view: &PlayerView, locale: Locale) -> Vec<Vec<String>> {
    call(view, locale)
        .into_iter()
        .flatten()
        .map(|line| {
            line.text
                .spans
                .iter()
                .filter_map(|span| match span {
                    Span::Keyword { entry, .. } => Some(entry.id.clone()),
                    _ => None,
                })
                .collect()
        })
        .collect()
}

fn absorbed_hit(over: Value) -> Value {
    let mut event = json!({ "type": "damageAbsorbed", "sourceId": "e1", "targetId": "u1", "absorbed": 3, "combat": false });
    for (key, value) in over.as_object().expect("an object") {
        event[key] = value.clone();
    }
    event
}

fn died(over: Value) -> Value {
    let mut event = json!({ "type": "destroyed", "instanceId": "u1", "defId": "core-032", "owner": "p1", "controller": "p1", "attack": 3, "maxHealth": 4, "killerId": null });
    for (key, value) in over.as_object().expect("an object") {
        event[key] = value.clone();
    }
    event
}

fn returned(over: Value) -> Value {
    let mut event = json!({ "type": "summoned", "player": "p1", "instanceId": "u1", "defId": "core-032", "row": "units", "lane": 1 });
    for (key, value) in over.as_object().expect("an object") {
        event[key] = value.clone();
    }
    event
}

fn healed(over: Value) -> Value {
    let mut event = json!({ "type": "healed", "targetId": "u1", "amount": 3 });
    for (key, value) in over.as_object().expect("an object") {
        event[key] = value.clone();
    }
    event
}

#[test]
fn a_hit_names_the_keyword_behind_it() {
    let panther = name_of("core-032");
    let vanilla = name_of("core-008");
    for via in ["Cleave", "Trample", "First Strike", "Pierce"] {
        let view = board(json!([
            hit(json!({ "sourceId": null, "amount": 3, "combat": true, "via": via })),
            hit(json!({ "sourceId": "e1", "amount": 3, "absorbed": 2, "via": via })),
            hit(json!({ "sourceId": null, "targetId": "hero-p1", "amount": 2, "combat": true, "via": via })),
            hit(json!({ "sourceId": null, "amount": 2, "combat": true, "absorbed": 1, "via": via })),
            absorbed_hit(json!({ "via": via })),
            absorbed_hit(json!({ "combat": true, "via": via })),
        ]));
        assert_eq!(
            english(&view),
            [
                format!("{panther} took 3 damage in combat ({via})"),
                format!("{vanilla} dealt 3 damage to {panther}, 2 absorbed by Armor ({via})"),
                format!("Your hero took 2 damage in combat ({via})"),
                format!("{panther} took 2 damage in combat, 1 absorbed by Armor ({via})"),
                format!("{panther}'s Armor absorbed 3 damage from {vanilla} ({via})"),
                format!("{panther}'s Armor absorbed 3 damage in combat ({via})"),
            ]
        );
        assert!(keywords(&view, Locale::En).iter().all(|ids| ids == &[via.to_string()]), "{via}");
    }
}

#[test]
fn a_heal_a_death_and_a_return_name_the_keyword_behind_them() {
    let panther = name_of("core-032");
    let view = board(json!([
        healed(json!({ "via": "Lifesteal" })),
        died(json!({ "via": "Poisonous" })),
        died(json!({ "via": "First Strike" })),
        returned(json!({ "via": "Reborn" })),
    ]));
    assert_eq!(
        english(&view),
        [
            format!("{panther} healed 3 (Lifesteal)"),
            format!("{panther} was destroyed (Poisonous)"),
            format!("{panther} was destroyed (First Strike)"),
            format!("{panther} came back in your lane 1 (Reborn)"),
        ]
    );
    assert_eq!(keywords(&view, Locale::En), [["Lifesteal"], ["Poisonous"], ["First Strike"], ["Reborn"]]);
}

#[test]
fn r2783001_events_without_via_read_as_they_did() {
    let panther = name_of("core-032");
    let vanilla = name_of("core-008");
    let view = board(json!([
        hit(json!({ "sourceId": null, "amount": 3, "combat": true })),
        hit(json!({ "sourceId": "e1", "amount": 3, "absorbed": 2 })),
        absorbed_hit(json!({ "combat": true })),
        absorbed_hit(json!({})),
        healed(json!({})),
        died(json!({})),
        returned(json!({})),
    ]));
    assert_eq!(
        english(&view),
        [
            format!("{panther} took 3 damage in combat"),
            format!("{vanilla} dealt 3 damage to {panther}, 2 absorbed by Armor"),
            format!("{panther}'s Armor absorbed 3 damage in combat"),
            format!("{panther}'s Armor absorbed 3 damage from {vanilla}"),
            format!("{panther} healed 3"),
            format!("{panther} was destroyed"),
            format!("{panther} entered your lane 1"),
        ]
    );
    assert!(keywords(&view, Locale::En).iter().all(Vec::is_empty));
}

#[test]
fn a_reader_of_chinese_reads_the_keyword_and_the_sentence_in_chinese() {
    let view = board(json!([
        hit(json!({ "sourceId": null, "amount": 3, "combat": true, "via": "Poisonous" })),
        returned(json!({ "via": "Reborn" })),
    ]));
    let lines = call(&view, Locale::ZhCn);
    let hit_line = lines[0].as_ref().expect("a line");
    let word = hit_line
        .text
        .spans
        .iter()
        .find_map(|span| match span {
            Span::Keyword { children, .. } => children.iter().find_map(|child| match child {
                Span::Text { text } => Some(text.clone()),
                _ => None,
            }),
            _ => None,
        })
        .expect("a keyword span");
    assert!(!word.is_ascii(), "{word}");
    assert!(hit_line.text.full.ends_with(&format!("（{word}）")), "{}", hit_line.text.full);
    let back = &lines[1].as_ref().expect("a line").text.full;
    assert!(back.contains("回到了") && back.ends_with('）'), "{back}");
    assert_eq!(keywords(&view, Locale::ZhCn), [["Poisonous"], ["Reborn"]]);
}

#[test]
fn a_hidden_card_or_source_names_no_keyword() {
    let view = board(json!([
        died(json!({ "instanceId": "hidden", "defId": "hidden" })),
        died(json!({ "instanceId": "hidden", "defId": "hidden", "via": "Poisonous" })),
        returned(json!({ "instanceId": "hidden", "defId": "hidden", "via": "Reborn" })),
        hit(json!({ "sourceId": "hidden", "amount": 2 })),
        absorbed_hit(json!({ "sourceId": "hidden" })),
    ]));
    assert!(keywords(&view, Locale::En).iter().all(Vec::is_empty));
    assert!(
        english(&view)
            .iter()
            .all(|line| !["Poisonous", "Reborn", "came back"].iter().any(|word| line.contains(word))),
        "{:?}",
        english(&view)
    );
}

#[test]
fn each_play_pairs_with_its_own_announce_by_the_event_itself() {
    let spell = name_of(SPELL);
    let view = board(json!([
        announce(json!(["u1"]), json!({})),
        play(json!({})),
        announce(json!(["hero-p1"]), json!({})),
        play(json!({})),
    ]));
    assert_eq!(
        english(&view),
        [
            format!("Opponent played {spell} for 1, aiming at {}", name_of("core-032")),
            format!("Opponent played {spell} for 1, aiming at your hero"),
        ]
    );
    assert_eq!(
        english(&board(json!([play(json!({})), hit(json!({}))]))),
        [
            format!("Opponent played {spell} for 1"),
            format!("{spell} dealt 4 damage to {}", name_of("core-032")),
        ]
    );
}

// ---- keywords, rolls and the rest

#[test]
fn a_keyword_granted_or_lost_is_a_glossary_term_in_the_line() {
    let view = board(json!([
        { "type": "keywordGranted", "instanceId": "u1", "keyword": { "kind": "Divine Shield" } },
        { "type": "keywordGranted", "instanceId": "u1", "keyword": { "kind": "Taunt" }, "lost": true },
    ]));
    let panther = name_of("core-032");
    let lines: Vec<LogLine> = call(&view, Locale::En).into_iter().flatten().collect();
    assert_eq!(lines[0].text.full, format!("{panther} gained Divine Shield"));
    assert_eq!(lines[1].text.full, format!("{panther} lost Taunt"));
    let term = lines[0].text.spans.iter().find_map(|span| match span {
        Span::Keyword { entry, children } => Some((entry.id.as_str(), children.clone())),
        _ => None,
    });
    assert_eq!(term, Some(("Divine Shield", vec![Span::Text { text: "Divine Shield".to_string() }])));
    for line in &lines {
        let flat: String = line
            .text
            .spans
            .iter()
            .map(|span| match span {
                Span::Text { text } => text.clone(),
                Span::Keyword { children, .. } => children
                    .iter()
                    .map(|child| match child {
                        Span::Text { text } => text.clone(),
                        _ => String::new(),
                    })
                    .collect(),
                _ => String::new(),
            })
            .collect();
        assert_eq!(flat, line.text.full);
    }
    let zh: Vec<LogLine> = call(&view, Locale::ZhCn).into_iter().flatten().collect();
    assert!(zh[0].text.full.ends_with("获得了圣盾"), "{}", zh[0].text.full);
}

#[test]
fn a_call_to_chaos_names_its_effects_in_the_words_the_reveal_shows_even_when_the_card_is_hidden() {
    let view = bare(json!([
        { "type": "chaosRolled", "player": "p2", "instanceId": "c1", "defId": "core-095",
          "effects": ["Heal your hero 35", "Summon a Chaos Golem", "Cast a random Call to Chaos"] },
        { "type": "chaosRolled", "player": "p2", "instanceId": "hidden", "defId": "hidden", "effects": ["Cast a random Call to Chaos", "Something new"] },
    ]));
    assert_eq!(
        english(&view),
        [
            format!(
                "{} rolled: Heal the caster's hero 35; Summon a Chaos Golem; Cast a random Call to Chaos",
                name_of("core-095")
            ),
            "Call to Chaos rolled: Cast a random Call to Chaos; Something new".to_string(),
        ]
    );
}

#[test]
fn every_effect_the_three_call_to_chaos_cards_can_roll_has_its_reel_words() {
    use jackioh_engine::subsystems::call_to_chaos::CHAOS_EFFECTS;
    use jackioh_engine::subsystems::call_to_chaos_meditative::CHAOS_MED_EFFECTS;
    use jackioh_engine::subsystems::call_to_chaos_plus::CHAOS_PLUS_EFFECTS;
    use jackioh_shared::face::data::CHAOS_NAMES;
    for (edition, effects) in [
        ("core-095", CHAOS_EFFECTS),
        ("classicplus-073", CHAOS_PLUS_EFFECTS),
        ("meditative-095", CHAOS_MED_EFFECTS),
    ] {
        let names = find(CHAOS_NAMES, edition).expect("the edition's table");
        for effect in effects {
            assert!(
                find(names, effect.label).is_some(),
                "{edition} has no reel words for {:?}",
                effect.label
            );
        }
        assert_eq!(names.len(), effects.len(), "{edition} names a clause the engine no longer rolls");
    }
}

#[test]
fn coins_and_dice_read_in_the_words_the_panel_lands_on() {
    let rolled = |kind: &str, sides: i32, rolls: Value, def_id: &str| {
        json!({ "type": "rolled", "player": "p1", "instanceId": if def_id == "hidden" { "hidden" } else { "c1" },
            "defId": def_id, "kind": kind, "sides": sides, "rolls": rolls })
    };
    let name = name_of("core-032");
    let view = bare(json!([
        rolled("coin", 2, json!([{ "faces": [1], "kept": 0 }]), "core-032"),
        rolled(
            "coin",
            2,
            json!([{ "faces": [1], "kept": 0 }, { "faces": [2, 1], "kept": 1 }, { "faces": [2], "kept": 0 }]),
            "core-032"
        ),
        rolled("die", 6, json!([{ "faces": [4], "kept": 0 }]), "core-032"),
        rolled("die", 6, json!([{ "faces": [4], "kept": 0 }, { "faces": [2, 5], "kept": 1 }]), "hidden"),
    ]));
    assert_eq!(
        english(&view),
        [
            format!("{name} flipped a coin: heads"),
            format!("{name} flipped 3 coins: 2 heads, 1 tails (Lucky rolled 1 more)"),
            format!("{name} rolled a 6-sided die: 4"),
            "A hidden card rolled 2 6-sided dice: 4; 5 (Lucky rolled 1 more)".to_string(),
        ]
    );
}

#[test]
fn glitch_marks_and_the_rest_of_the_late_sets_read_as_one_sentence_each() {
    let view = bare(json!([
        { "type": "glitched", "player": "p1", "outcome": "swap" },
        { "type": "fengShui", "instanceId": "c1", "sourceId": "c2", "player": "p2", "outcome": "positive" },
        { "type": "marked", "instanceId": "hidden", "mark": "steal", "color": "purple", "added": true },
        { "type": "marked", "instanceId": "hidden", "mark": "steal", "color": "purple", "added": false },
        { "type": "marked", "instanceId": "hidden", "mark": "novel", "color": "purple", "added": true },
        { "type": "swapped", "what": "health" },
        { "type": "rotated", "direction": "left" },
        { "type": "redirected", "what": "damage", "fromId": "a", "toId": "hero-p1", "byInstanceId": null },
        { "type": "voteCast", "player": "p2", "instanceId": "hidden", "defId": "hidden", "votes": 1, "needed": 3 },
        { "type": "votedOut", "player": "p1", "ballots": [{ "instanceId": "hidden", "defId": "hidden" }] },
        { "type": "fled", "player": "p2", "opponent": "loss" },
        { "type": "marketBought", "player": "p2", "instanceId": "hidden", "defId": "hidden", "radiant": null, "credits": 4 },
        { "type": "stolen", "instanceId": "c1", "defId": "hidden", "from": "p1", "to": "p2", "zone": "library" },
        { "type": "libraryOverflow", "player": "p1", "instanceId": "hidden", "defId": "hidden", "outcome": "ceased" },
        { "type": "counterChanged", "instanceId": "hidden", "counter": "plague", "value": 2 },
        { "type": "emoted", "player": "p2", "emote": "thanks" },
    ]));
    let lines = english(&view);
    assert!(lines[0].ends_with(": the players swap seats"), "{}", lines[0]);
    assert_eq!(
        lines[1..],
        [
            "The opponent's play was auspicious (吉)",
            "A card was marked (Steal)",
            "A card was marked (Mark)",
            "Both players swapped hero Health",
            "The board rotated left",
            "A hit was redirected to your hero",
            "A hidden card voted to remove your opponent (1 of 3)",
            "A hidden card agreed: you removed from the game",
            "Opponent escaped the universe, leaving the other side a loss",
            "Opponent bought a card for 4 Credits",
            "Opponent stole a card from your deck",
            "A card could not go into your deck: it ceased to exist",
            "A Unit Plague Counters: 2",
            "Opponent emoted",
        ]
        .map(String::from)
    );
}

/// R4821002: a ceased card may come from a deck with room (R4821000), so neither locale calls the deck full.
#[test]
fn r4821002_a_ceased_card_is_logged_as_ceased_never_as_a_full_deck() {
    let view = bare(json!([
        { "type": "libraryOverflow", "player": "p2", "instanceId": "t1", "defId": "core-t-sheep", "outcome": "ceased" },
    ]));
    assert_eq!(
        english(&view),
        vec![format!(
            "{} could not go into the opponent's deck: it ceased to exist",
            name_of("core-t-sheep")
        )]
    );
    let chinese = &said(&view, Locale::ZhCn)[0];
    assert!(chinese.contains("不复存在"), "{chinese}");
    assert!(!chinese.contains("已满"), "{chinese}");
}

#[test]
fn r437_each_mark_is_named_as_its_badge_says() {
    let marks = [
        ("steal", "Steal"),
        ("berserk", "Berserk"),
        ("frozen", "Frozen"),
        ("destroy", "Destroy"),
        ("allure", "Allure"),
        ("duo", "Duo"),
        ("endOfTurn", "End of turn"),
    ];
    let events: Vec<Value> = marks
        .iter()
        .map(|(mark, _)| json!({ "type": "marked", "instanceId": "hidden", "mark": mark, "color": "purple", "added": true }))
        .collect();
    let want: Vec<String> = marks.iter().map(|(_, name)| format!("A card was marked ({name})")).collect();
    let view = bare(Value::Array(events));
    assert_eq!(english(&view), want);
    // R1303: a mark named after a glossary term reads that term's Chinese word.
    let chinese = said(&view, Locale::ZhCn);
    for (mark, word) in [("steal", "夺取"), ("allure", "迷惑")] {
        let at = marks.iter().position(|(listed, _)| *listed == mark).expect("a listed mark");
        assert!(chinese[at].contains(word), "{mark}: {}", chinese[at]);
    }
}

#[test]
fn r404_a_quests_line_says_its_words_while_the_card_lists_it_open() {
    let quest = json!({
        "open": [{ "id": "q1", "text": "Play 3 Spells", "progress": 1, "goal": 3, "rewards": [] }],
        "auras": [],
    });
    let view = view(
        side(
            "p1",
            json!({ "units": [unit("p1", "u1", "core-032", json!({ "quest": quest })), null, null, null, null] }),
        ),
        side("p2", json!({ "hand": { "count": 4 } })),
        json!([
            { "type": "questProgressed", "player": "p1", "instanceId": "u1", "quest": "q1", "progress": 1, "goal": 3 },
            { "type": "questProgressed", "player": "p1", "instanceId": "u1", "quest": "q2", "progress": 2, "goal": 5 },
        ]),
    );
    let panther = name_of("core-032");
    assert_eq!(
        english(&view),
        [format!("Your {panther} quest: Play 3 Spells, 1/3"), format!("Your {panther} quest: 2/5"),]
    );
}

/// R177, R97, R370: a cost redacted to a negative sentinel says only that it changed; a backrow card is a
/// face-down trap, a summoned one a hidden card, only where the viewer may not read it; a transformed card is
/// hidden only where both sides are; a countered card is stolen only into its counterer's hand.
#[test]
fn r177_r97_costs_summons_transforms_and_counters_say_what_the_viewer_may_read() {
    let view = board(json!([
        { "type": "costChanged", "instanceId": "u1", "cost": -1 },
        { "type": "costChanged", "instanceId": "u1", "cost": 0 },
        { "type": "costChanged", "instanceId": "u1", "cost": 2 },
        { "type": "summoned", "player": "p2", "instanceId": "w1", "defId": "core-006", "row": "backrow", "lane": 1 },
        { "type": "summoned", "player": "p2", "instanceId": "hidden", "defId": "hidden", "row": "units", "lane": 2 },
        { "type": "transformed", "instanceId": "hidden", "fromDefId": "hidden", "toDefId": "core-020", "newInstanceId": "t1" },
        { "type": "countered", "player": "p2", "instanceId": "c1", "defId": "core-020", "byInstanceId": null, "to": "hand" },
        { "type": "countered", "player": "p2", "instanceId": "c2", "defId": "core-020", "byInstanceId": null, "to": "graveyard" },
    ]));
    let lines = english(&view);
    let (panther, well, other) = (name_of("core-032"), name_of("core-006"), name_of("core-020"));
    assert_eq!(
        lines[..3],
        [
            format!("{panther} changed cost"),
            format!("{panther} now costs (0)"),
            format!("{panther} now costs (2)"),
        ]
    );
    assert!(lines[3].starts_with(&format!("{well} entered")), "{}", lines[3]);
    assert!(lines[4].starts_with("A hidden card entered"), "{}", lines[4]);
    assert_eq!(
        lines[5..],
        [
            format!("A hidden card became {other}"),
            format!("{other} was countered and stolen"),
            format!("{other} was countered"),
        ]
    );
}

/// R97: a pile's card is named by its instance, in Chinese where shown so; one that left fused or
/// transformed, by what it became; a hidden definition never by the sentinel.
#[test]
fn r97_a_piles_card_and_one_that_became_another_are_named_by_their_instance() {
    let view = view(
        side(
            "p1",
            json!({ "graveyard": [
                { "instanceId": "g0", "defId": "core-008", "radiant": false, "cost": 1 },
                { "instanceId": "g1", "defId": "core-020", "radiant": false, "cost": 2 },
                { "instanceId": "g2", "defId": "meditative-023", "radiant": false, "cost": 3, "chinese": true },
            ] }),
        ),
        side("p2", json!({ "hand": { "count": 4 } })),
        json!([
            { "type": "costChanged", "instanceId": "g1", "cost": 1 },
            { "type": "costChanged", "instanceId": "g2", "cost": 1 },
            { "type": "fused", "instanceIds": ["a", "b"], "resultInstanceId": "f1", "defId": "core-032" },
            { "type": "costChanged", "instanceId": "f1", "cost": 1 },
            { "type": "transformed", "instanceId": "x1", "fromDefId": "core-008", "toDefId": "core-020", "newInstanceId": "x2" },
            { "type": "costChanged", "instanceId": "x1", "cost": 1 },
            { "type": "discarded", "instanceId": "d1", "defId": "hidden", "owner": "p2" },
            { "type": "costChanged", "instanceId": "d1", "cost": 1 },
        ]),
    );
    let costs: Vec<String> =
        english(&view).into_iter().filter(|line| line.ends_with("now costs (1)")).collect();
    let other = name_of("core-020");
    assert_eq!(
        costs,
        [
            format!("{other} now costs (1)"),
            format!("{} now costs (1)", chinese_name_of("meditative-023")),
            format!("{} now costs (1)", name_of("core-032")),
            format!("{other} now costs (1)"),
            "A card now costs (1)".to_string(),
        ]
    );
}

/// R1301, R97: a sentinel definition names no card, even for an instance the view shows in Chinese.
#[test]
fn r1301_a_hidden_definition_is_a_hidden_card_whatever_its_instance() {
    let view = view(
        side(
            "p1",
            json!({ "units": [unit("p1", "u5", "meditative-023", json!({ "chinese": true })), null, null, null, null] }),
        ),
        side("p2", json!({ "hand": { "count": 4 } })),
        json!([{ "type": "summoned", "player": "p1", "instanceId": "u5", "defId": "hidden", "row": "units", "lane": 2 }]),
    );
    let lines = english(&view);
    assert!(lines[0].starts_with("A hidden card entered"), "{lines:?}");
}

/// The card a line opens: the card a transform made, and one no longer Radiant, by its own instance.
#[test]
fn a_transformed_or_deradianted_cards_line_opens_that_card() {
    let view = board(json!([
        { "type": "transformed", "instanceId": "u1", "fromDefId": "core-032", "toDefId": "core-020", "newInstanceId": "t1" },
        { "type": "deradianted", "instanceId": "u1", "defId": "core-032", "zone": { "z": "field", "player": "p1", "row": "units", "lane": 1 } },
    ]));
    assert_eq!(
        cards(&view),
        [("core-020".to_string(), Some("t1".to_string())), ("core-032".to_string(), Some("u1".to_string())),]
    );
}

#[test]
fn a_gap_says_events_may_be_missing_in_the_readers_language() {
    let line = |locale| match apply(&LogCall::Gap { locale }) {
        LogAnswer::Line { line } => line,
        other => panic!("a line, got {other:?}"),
    };
    let english = line(Locale::En);
    assert_eq!(
        (english.event.as_str(), english.text.full.as_str()),
        ("gap", "Some events may be missing here")
    );
    assert!(english.card.is_none());
    assert_eq!(line(Locale::ZhCn).text.full, "此处可能缺少一些事件");
}

#[test]
fn the_answer_is_json_a_host_can_read_with_one_entry_for_each_event() {
    let view = board(json!([
        { "type": "drawn", "player": "p1", "instanceId": "c1", "defId": "core-011" },
        { "type": "manaSpent", "player": "p1", "amount": 1, "for": "play" },
        { "type": "cardPlayed", "player": "p2", "instanceId": "c7", "defId": "core-032", "costPaid": 2 },
    ]));
    let request = serde_json::to_value(LogCall::View {
        view: Box::new(view),
        locale: Locale::ZhCn,
        battlegrounds: false,
    })
    .expect("JSON");
    assert_eq!(request["call"], "view");
    assert_eq!(request["locale"], "zh-CN");
    let call: LogCall = serde_json::from_value(request).expect("a LogCall");
    let answer = serde_json::to_value(apply(&call)).expect("JSON");
    assert_eq!(answer["answer"], "lines");
    let lines = answer["lines"].as_array().expect("an array");
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[1], Value::Null);
    assert_eq!(lines[2]["event"], "cardPlayed");
    assert_eq!(lines[2]["card"]["defId"], "core-032");
    assert!(lines[0].get("card").is_none(), "a line with no card carries none");
}

// ---- a Battlegrounds fight

/// The lines of a board with a Starship on `p1`'s side that launched as "Ember of Departure", as a fight's replay names
/// its definition.
fn fought(events: Value, locale: Locale) -> Vec<Option<String>> {
    let hull = registered_catalog()["stinkyscape-t-dormant-starship"].clone();
    let mut named = hull;
    named.name = "Ember of Departure".to_string();
    let mut view = board(events);
    view.defs = Some([(SHIP.to_string(), named)].into_iter().collect());
    let call = LogCall::View { view: Box::new(view), locale, battlegrounds: true };
    match apply(&call) {
        LogAnswer::Lines { lines } => lines.into_iter().map(|line| line.map(|line| line.text.full)).collect(),
        other => panic!("lines, got {other:?}"),
    }
}

const SHIP: &str = "t-1:stinkyscape-t-dormant-starship!+core-008";

#[test]
fn r10317001_a_fight_is_told_in_the_modes_words() {
    let events = json!([
        { "type": "manaChanged", "player": "p1", "current": 1, "max": 1 },
        { "type": "enteredGraveyard", "instanceId": "u1", "defId": "core-032", "owner": "p1" },
        { "type": "addedToHand", "player": "p1", "instanceId": "c1", "defId": "core-011" },
        { "type": "shuffledIn", "player": "p1", "instanceId": "c1", "defId": "core-011", "position": 0 },
        { "type": "summoned", "player": "p1", "instanceId": "s1", "defId": "stinkyscape-t-dormant-starship", "row": "backrow", "lane": 3 },
        { "type": "marked", "instanceId": "u1", "mark": "duo", "color": "red", "added": true },
        { "type": "healed", "targetId": "hero-p1", "amount": 2 },
        { "type": "cardPlayed", "player": "p1", "instanceId": "c2", "defId": "core-044", "costPaid": 0 },
        { "type": "marked", "instanceId": "u1", "mark": "frozen", "color": "blue", "added": true },
        { "type": "starshipFused", "player": "p2", "instanceId": "s1", "pieceId": "c3", "defId": "core-008", "pieces": 2 },
        { "type": "destroyed", "instanceId": "s9", "defId": SHIP, "owner": "p1", "controller": "p1", "attack": 3, "maxHealth": 4, "killerId": null },
        { "type": "attackDeclared", "attackerId": "u1", "targetId": "e1", "forced": true },
        { "type": "damage", "sourceId": "u1", "targetId": "e1", "amount": 3, "combat": true, "absorbed": 0 },
        { "type": "damageNullified", "instanceId": "u1", "sourceId": "e1", "targetId": "u1", "amount": 3, "combat": true },
    ]);
    let (unit, foe, spell) = (name_of("core-032"), name_of("core-008"), name_of("core-044"));
    let told: Vec<Option<String>> = fought(events.clone(), Locale::En);
    assert!(told[..7].iter().all(Option::is_none), "{told:?}");
    let told: Vec<String> = told.into_iter().flatten().collect();
    assert_eq!(
        told,
        [
            format!("You cast {spell}"),
            format!("{unit} was Frozen"),
            format!("{foe} joined the opponent's Starship"),
            "Ember of Departure was destroyed".to_string(),
            format!("{unit} attacked {foe}"),
            format!("{foe} took 3 damage"),
            format!("{unit} prevented 3 damage to {unit}"),
        ]
    );
    let chinese: Vec<String> = fought(events.clone(), Locale::ZhCn).into_iter().flatten().collect();
    assert_eq!(chinese[1], format!("{}被冻结了", chinese_name_of("core-032")));
    assert_eq!(chinese[3], "Ember of Departure被消灭了");

    let own = english(&board(events));
    for line in [
        "You have 1/1 mana".to_string(),
        format!("{unit} went to your graveyard"),
        format!("You played {spell} for 0"),
    ] {
        assert!(own.contains(&line), "the card game still says {line:?}");
    }
}

#[test]
fn r10354001_a_fight_says_what_the_card_games_words_do_not() {
    let events = json!([
        { "type": "buffed", "instanceId": "u1", "attack": -11, "health": 0 },
        { "type": "buffed", "instanceId": "e1", "attack": 11, "health": 0 },
        { "type": "buffed", "instanceId": "e1", "attack": -20, "health": -77 },
        { "type": "buffed", "instanceId": "e1", "attack": 2, "health": 1 },
        { "type": "counterChanged", "instanceId": "u1", "counter": "burn", "value": 6 },
        { "type": "counterChanged", "instanceId": "u1", "counter": "burn", "value": 0 },
        { "type": "locked", "player": "p1", "row": "units", "lane": 1 },
        { "type": "held", "player": "p2", "instanceId": "e1", "defId": "core-008", "holderId": "u1" },
        { "type": "trapFired", "instanceId": "t1", "defId": "battlegrounds-055", "controller": "p2", "row": "backrow", "lane": 1 },
        { "type": "trapFired", "instanceId": "t2", "defId": "battlegrounds-095", "controller": "p2", "row": "backrow", "lane": 2 },
    ]);
    let (unit, foe) = (name_of("core-032"), name_of("core-008"));
    let told: Vec<String> = fought(events.clone(), Locale::En).into_iter().flatten().collect();
    assert_eq!(
        told,
        [
            format!("{unit} lost 11 Attack"),
            format!("{foe} gained 11 Attack"),
            format!("{foe} lost 20 Attack and 77 Health"),
            format!("{foe} gained +2/+1"),
            format!("{unit} takes 6 more damage after its side's next attack"),
            "Your lane 1 is closed for the rest of the fight".to_string(),
            format!("{foe} is in {unit} now"),
            format!("The opponent's Field Trap {} fired", name_of("battlegrounds-055")),
            format!("The opponent's Trap {} fired", name_of("battlegrounds-095")),
        ]
    );
    let chinese: Vec<String> = fought(events.clone(), Locale::ZhCn).into_iter().flatten().collect();
    assert_eq!(chinese[0], format!("{}失去了11点攻击力", chinese_name_of("core-032")));

    let own = english(&board(events));
    for line in [
        format!("{unit} got −11/+0"),
        format!("{foe} is held beneath {unit}"),
        "Your lane 1 was locked".to_string(),
    ] {
        assert!(own.contains(&line), "the card game still says {line:?}, not {own:?}");
    }
}

// ---- every sentence has its translation

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn ends_in_call(before: &str, call: &str) -> bool {
    before.trim_end().strip_suffix(call).is_some_and(|rest| !rest.ends_with(is_ident))
}

/// The English sentences the log writes (`s(`'s and `say(`'s literal first arguments, `=> "…"` values, lines
/// of their own), which the dictionary must hold for Chinese.
fn sentences() -> Vec<String> {
    let mut out = Vec::new();
    for source in [
        include_str!("../src/log/lines.rs"),
        include_str!("../src/log/fights.rs"),
        include_str!("../src/log/names.rs"),
    ] {
        let source = source.split("#[cfg(test)]").next().unwrap_or(source);
        let mut previous = "";
        for line in source.lines().map(str::trim).filter(|line| !line.starts_with("//")) {
            let named_param = ends_in_call(previous, "p(");
            previous = line;
            let mut rest = line;
            while let Some(open) = rest.find('"') {
                let body = &rest[open + 1..];
                let mut close = 0;
                while close < body.len()
                    && !(body.as_bytes()[close] == b'"'
                        && (close == 0 || body.as_bytes()[close - 1] != b'\\'))
                {
                    close += 1;
                }
                if close >= body.len() {
                    break;
                }
                let before = &rest[..open];
                let after = body[close + 1..].trim();
                let alone = before.trim().is_empty() && (after.is_empty() || after == ",") && !named_param;
                let sentence = ends_in_call(before, "s(")
                    || ends_in_call(before, "say(")
                    || ends_in_call(before, "unwrap_or(")
                    || ends_in_call(before, "Some(")
                    || before.trim_end().ends_with("=>")
                    || alone;
                if sentence && !body[..close].is_empty() {
                    out.push(body[..close].replace("\\\"", "\""));
                }
                rest = &body[close + 1..];
            }
        }
    }
    out
}

const BUILT: &[&str] = &["Some events may be missing here", "Unknown effect", "ATK", "DEF"];

/// The sentences with no entry on purpose: the web's dictionary has none either, so they read as written.
const READ_AS_WRITTEN: &[&str] = &["X", "Duo", "Mark", "Unknown effect"];

#[test]
fn every_sentence_the_log_writes_has_a_chinese_entry() {
    let mut found = sentences();
    assert!(found.len() > 150, "the scan found only {} sentences", found.len());
    found.extend(BUILT.iter().map(|sentence| sentence.to_string()));
    for (_, names) in jackioh_shared::face::data::CHAOS_NAMES {
        found.extend(names.iter().map(|(_, name)| name.to_string()));
    }
    let missing: Vec<&String> = found
        .iter()
        .filter(|sentence| !READ_AS_WRITTEN.contains(&sentence.as_str()) && find(ZH_CN, sentence).is_none())
        .collect();
    assert!(missing.is_empty(), "no zh-CN entry for: {missing:#?}");
}

#[test]
fn every_chinese_entry_keeps_the_tokens_of_its_english_key() {
    fn tokens(text: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            match rest[open..].find('}') {
                Some(close) => {
                    out.push(rest[open + 1..open + close].to_string());
                    rest = &rest[open + close + 1..];
                }
                None => break,
            }
        }
        out.sort();
        out
    }
    for (english, chinese) in ZH_CN {
        assert_eq!(tokens(english), tokens(chinese), "{english:?} -> {chinese:?}");
    }
}

#[test]
fn a_game_of_jlore_jlards_says_its_mana_with_no_maximum_and_names_its_own_counts() {
    let side = json!({
        "valor": 0, "prophet": 0, "buys": 1, "glory": 0, "gloryPaid": 0, "bought": [],
        "nextBuy": { "discount": 0, "toHand": false },
    });
    let mut game = bare(json!([
        { "type": "manaChanged", "player": "p1", "current": 7, "max": 7 },
        { "type": "manaChanged", "player": "p2", "current": 2, "max": 7 },
        { "type": "valorChanged", "player": "p1", "amount": 3, "total": 12 },
        { "type": "prophetChanged", "player": "p2", "amount": 1, "total": 4 },
        { "type": "gloryReached", "player": "p1", "threshold": 10 },
    ]));
    assert_eq!(english(&game)[0], "You have 7/7 mana", "a duel's line keeps its maximum");
    game.jlards = Some(
        serde_json::from_value(json!({
            "piles": [], "you": side, "opponent": side, "goal": 100, "thresholds": [10, 30, 60],
        }))
        .expect("a JlardsView"),
    );
    assert_eq!(
        english(&game),
        [
            "You have 7 mana",
            "Opponent has 2 mana",
            "Your Valor is 12",
            "The opponent's Prophet is 4",
            "Your Glory at 10 Valor is won",
        ]
    );
    assert!(said(&game, Locale::ZhCn).iter().all(|line| !line.contains("mana") && !line.contains("Valor")));
}
