//! The face model (`src/face/`, #3106) in both locales, through `apply` as a host calls it: JSON in and out.

use jackioh_engine::catalog::registered_catalog;
use jackioh_engine::wire::PlayerId;
use jackioh_engine::wire::{Keyword, KeywordKind, keyword_key};
use jackioh_shared::face::{
    FaceAnswer, FaceCall, FaceModel, Language, Locale, Span, Tongue, apply, apply_in,
};
use serde_json::{Value, json};

fn ready() {
    jackioh_cards::register_all();
}

fn call(request: Value) -> FaceAnswer {
    let request: FaceCall = serde_json::from_value(request).expect("a FaceCall");
    apply(&request)
}

fn face_of(answer: FaceAnswer) -> FaceModel {
    match answer {
        FaceAnswer::Face { face } => *face,
        other => panic!("expected a face, got {other:?}"),
    }
}

fn locale_name(locale: Locale) -> &'static str {
    match locale {
        Locale::En => "en",
        Locale::ZhCn => "zh-CN",
        other => panic!("{other:?} is not compiled in"),
    }
}

fn printed(id: &str, radiant: bool, locale: Locale) -> FaceModel {
    ready();
    face_of(call(
        json!({ "call": "card", "locale": locale_name(locale), "source": { "defId": id, "radiant": radiant } }),
    ))
}

fn in_play(id: &str, radiant: bool, locale: Locale, extra: Value) -> FaceModel {
    ready();
    let mut source = json!({ "defId": id, "radiant": radiant, "inPlay": {} });
    for (key, value) in extra.as_object().expect("an object") {
        if key == "inPlay" {
            source["inPlay"] = value.clone();
        } else {
            source[key] = value.clone();
        }
    }
    face_of(call(
        json!({ "call": "card", "locale": locale_name(locale), "source": source }),
    ))
}

fn words(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|span| match span {
            Span::Text { text } | Span::Number { text, .. } | Span::Value { text, .. } => text.clone(),
            Span::Keyword { children, .. } | Span::Card { children, .. } | Span::Mark { children } => {
                words(children)
            }
        })
        .collect()
}

fn marked(spans: &[Span]) -> Vec<String> {
    let mut out = Vec::new();
    for span in spans {
        match span {
            Span::Mark { children } => out.push(words(children)),
            Span::Keyword { children, .. } | Span::Card { children, .. } => out.extend(marked(children)),
            _ => {}
        }
    }
    out
}

#[test]
fn a_unit_as_printed_has_its_name_type_stats_keywords_and_text() {
    let face = printed("core-020", false, Locale::En);
    assert_eq!(
        (face.name.as_str(), face.type_line.as_str(), face.known),
        ("Pointmaster", "Unit", true)
    );
    assert_eq!(face.text.full, "Rush, First Strike");
    let terms: Vec<&str> = flatten(&face.text.spans)
        .into_iter()
        .filter_map(|span| match span {
            Span::Keyword { entry, .. } => Some(entry.id.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(terms, vec!["Rush", "First Strike"]);
    let stats = face.stats.expect("a unit has stats");
    assert_eq!((stats.attack, stats.health, stats.max_health), (6, 1, 1));
    assert!(!face.in_play && face.printed.is_none() && face.badges.is_empty());
}

#[test]
fn a_radiant_face_marks_what_the_base_face_lacks() {
    let face = printed("core-011", true, Locale::En);
    assert_eq!(face.text.full, "Charge, First Strike");
    assert_eq!(marked(&face.text.spans), vec!["Charge"]);
    assert_eq!(
        face.stats
            .expect("stats")
            .grew
            .map(|grew| (grew.attack, grew.health)),
        Some((true, true))
    );
}

#[test]
fn every_catalog_card_has_a_face_in_both_locales_whose_spans_say_its_text() {
    ready();
    for (id, def) in registered_catalog() {
        // Glitch's words are corrupted wherever a lookup answers for it (`face/glitch.rs`).
        if id == jackioh_engine::config::GLITCH_DEF_ID {
            continue;
        }
        for radiant in [false, true] {
            for locale in [Locale::En, Locale::ZhCn] {
                let face = printed(id, radiant, locale);
                assert_eq!(
                    words(&face.text.spans),
                    face.text.full,
                    "{id} {radiant} {locale:?}"
                );
                assert!(face.known && !face.name.is_empty(), "{id}");
                if locale == Locale::En {
                    let written = if radiant {
                        &def.radiant.text
                    } else {
                        &def.base.text
                    };
                    let filled = jackioh_engine::wire::fill_params(
                        def,
                        if radiant {
                            jackioh_engine::wire::FaceKind::Radiant
                        } else {
                            jackioh_engine::wire::FaceKind::Base
                        },
                        None,
                    );
                    let filled = jackioh_shared::face::heroic::shown_text(&filled, &[], Tongue::English);
                    assert_eq!(face.text.full, filled, "{id}: {written}");
                    assert_eq!(face.name, def.name, "{id}");
                }
            }
        }
    }
}

#[test]
fn a_reader_of_chinese_reads_every_card_from_the_chinese_table() {
    let face = printed("core-001", false, Locale::ZhCn);
    assert_eq!(face.name, "大D守卫");
    assert_eq!(face.chinese, Some(true));
    assert_eq!(face.english_name.as_deref(), Some("Big D-fender"));
    assert_eq!(face.type_line, "单位");
    assert_eq!(
        face.english_text.as_deref(),
        Some("Aura: Your Units in Defense Position have +2 Attack and +2 Armor.")
    );
    assert_eq!(
        face.glossary
            .iter()
            .map(|entry| entry.id.as_str())
            .collect::<Vec<_>>(),
        vec!["Aura", "Armor"]
    );
    assert_eq!(face.glossary[0].label, "光环");
}

#[test]
fn a_card_the_view_flags_chinese_is_chinese_for_a_reader_of_english() {
    let face = in_play("core-001", false, Locale::En, json!({ "chinese": true }));
    assert_eq!(face.name, "大D守卫");
    assert_eq!(face.flagged, Some(true));
    let vanilla = in_play(
        "core-001",
        false,
        Locale::En,
        json!({ "chinese": true, "inPlay": { "vanilla": true } }),
    );
    assert_eq!(vanilla.text.full, "Vanilla: its text is gone");
}

#[test]
fn a_cost_reads_against_the_printed_one() {
    let down = in_play("core-001", false, Locale::En, json!({ "liveCost": 1 }));
    assert_eq!((down.cost.text.as_str(), down.cost.value.as_str()), ("1", "1"));
    assert_eq!(serde_json::to_value(down.cost.tone).unwrap(), "down");
    let up = in_play("core-001", false, Locale::En, json!({ "liveCost": 3 }));
    assert_eq!(serde_json::to_value(up.cost.tone).unwrap(), "up");
    let printed = printed("core-001", false, Locale::En);
    assert_eq!(serde_json::to_value(printed.cost.tone).unwrap(), "base");
    assert_eq!(printed.cost.alt, None);
}

#[test]
fn a_card_nobody_can_name_is_drawn_by_its_id() {
    let face = printed("core-999", false, Locale::En);
    assert!(!face.known);
    assert_eq!(
        (
            face.name.as_str(),
            face.cost.text.as_str(),
            face.rarity,
            face.index
        ),
        ("core-999", "?", None, None)
    );
}

#[test]
fn a_heroic_power_prints_only_the_power_it_rolled() {
    let face = in_play(
        "core-098",
        false,
        Locale::En,
        json!({ "inPlay": { "power": { "name": "recruit" } } }),
    );
    assert_eq!(
        face.text.full,
        // R3551002: Expedition Map costs (2) since S01, (1) less than its old (3).
        "Indestructible\nExpedition Map\nActivate: Spend (2): Recruit a permanent."
    );
    assert!(face.printed.is_some(), "the collection's text is shown beside it");
    let radiant = in_play(
        "core-098",
        true,
        Locale::En,
        json!({ "inPlay": { "power": { "name": "recruit" } } }),
    );
    assert_eq!(marked(&radiant.text.spans), vec!["Make it Radiant"]);
}

#[test]
fn call_to_chaos_reads_question_marks_in_play_and_keeps_its_text_in_the_collection() {
    let hidden = in_play("core-095", false, Locale::En, json!({}));
    assert_eq!(hidden.text.full, "???");
    assert!(hidden.printed.is_none());
    assert_ne!(printed("core-095", false, Locale::En).text.full, "???");
    assert_eq!(
        in_play("classicplus-073", true, Locale::En, json!({})).text.full,
        "!!!"
    );
}

#[test]
fn a_vanilla_unit_says_its_text_is_gone_and_prints_its_keywords_as_gained() {
    let face = in_play(
        "core-020",
        false,
        Locale::En,
        json!({ "live": { "attack": 7, "health": 1, "maxHealth": 1, "keywords": [{ "kind": "First Strike" }] }, "inPlay": { "vanilla": true } }),
    );
    assert_eq!(face.text.full, "Vanilla: its text is gone");
    assert!(face.vanilla);
    assert_eq!(face.gained_line.full, "First Strike");
    assert_eq!(
        in_play(
            "core-020",
            false,
            Locale::ZhCn,
            json!({ "inPlay": { "vanilla": true } })
        )
        .text
        .full,
        "白板化：它的文字已消失"
    );
}

#[test]
fn a_number_the_view_moved_is_a_span_that_says_which_way() {
    ready();
    let (id, def) = registered_catalog()
        .iter()
        .find(|(_, def)| {
            def.params.as_ref().is_some_and(|params| !params.is_empty()) && def.base.text.contains('{')
        })
        .expect("a card with a declared number");
    let param = &def.params.as_ref().expect("params")[0];
    let face = in_play(
        id,
        false,
        Locale::En,
        json!({ "inPlay": { "params": { param.key.clone(): param.base + 1 } } }),
    );
    let numbers: Vec<&Span> = flatten(&face.text.spans)
        .into_iter()
        .filter(|span| matches!(span, Span::Number { .. }))
        .collect();
    assert_eq!(numbers.len(), 1, "{id}");
    assert!(matches!(numbers[0], Span::Number { printed, .. } if *printed == param.base));
    assert!(face.tuning.is_some());
}

fn flatten(spans: &[Span]) -> Vec<&Span> {
    let mut out = Vec::new();
    for span in spans {
        out.push(span);
        if let Span::Keyword { children, .. } | Span::Card { children, .. } | Span::Mark { children } = span {
            out.extend(flatten(children));
        }
    }
    out
}

#[test]
fn a_formula_value_prints_after_its_label() {
    let face = in_play(
        "core-020",
        false,
        Locale::En,
        json!({ "inPlay": { "preview": [{ "label": "First Strike", "value": 3 }] } }),
    );
    let value = flatten(&face.text.spans)
        .into_iter()
        .find(|span| matches!(span, Span::Value { .. }))
        .expect("a value");
    assert!(matches!(value, Span::Value { text, value, .. } if text == "{3}" && value == "3"));
    assert_eq!(face.values.len(), 1);
    assert_eq!(words(&face.text.spans), "Rush, First Strike {3}");
}

#[test]
fn a_dormant_frozen_card_wears_its_badges_in_rail_order() {
    let face = in_play(
        "core-020",
        false,
        Locale::En,
        json!({ "inPlay": { "brittle": 2, "frozen": true, "dormant": { "turns": 2 } } }),
    );
    let kinds: Vec<String> = face
        .badges
        .iter()
        .map(|badge| {
            serde_json::to_value(badge.kind)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(kinds, vec!["brittle", "frozen", "dormant"]);
    assert_eq!(face.badges[0].words, "Brittle 2: crumbles at 0");
    assert_eq!(face.badges[2].text.as_deref(), Some("\u{263E}\u{FE0E}2"));
    let chinese = in_play(
        "core-020",
        false,
        Locale::ZhCn,
        json!({ "inPlay": { "brittle": 2 } }),
    );
    assert_eq!(chinese.badges[0].words, "易碎2：降至0时碎裂");
    assert_eq!(
        face.glossary
            .iter()
            .map(|entry| entry.id.as_str())
            .collect::<Vec<_>>(),
        vec!["Rush", "First Strike", "Brittle"]
    );
}

#[test]
fn a_copier_prints_the_spell_text_the_view_says_it_has() {
    ready();
    let spell = registered_catalog().get("core-044").expect("True Strike");
    let face = in_play(
        "classic-057",
        false,
        Locale::En,
        json!({ "inPlay": { "copies": { "def": spell, "radiant": false } } }),
    );
    let copied = jackioh_engine::wire::fill_params(spell, jackioh_engine::wire::FaceKind::Base, None);
    assert!(face.text.full.contains(&copied), "{}", face.text.full);
    assert_eq!(
        face.copying.as_ref().map(|copying| copying.def_id.as_str()),
        Some("core-044")
    );
}

#[test]
fn a_quest_card_prints_the_stage_it_stands_at() {
    let face = in_play("stinkyscape-007", false, Locale::En, json!({}));
    let quest = face.quest_box.expect("a quest box");
    assert!(quest.less);
    assert!(
        quest.text.full.contains("Stage 1 of 3, Initiation. Quest: "),
        "{}",
        quest.text.full
    );
}

#[test]
fn the_summit_prints_its_header_and_the_next_ascent_line() {
    let face = in_play(
        "meditative-008",
        false,
        Locale::En,
        json!({ "inPlay": { "preview": [{ "label": "Ascent level", "value": 2 }] } }),
    );
    assert_eq!(face.ascent, Some(2));
    let summit = face.summit.expect("a summit text");
    assert!(
        summit.full.contains("Ascent 2:") && !summit.full.contains("Ascent 1:"),
        "{}",
        summit.full
    );
    assert!(face.has_short_form);
}

#[test]
fn a_text_with_terms_is_spans_with_the_terms_in_bold() {
    let answer = call(json!({ "call": "text", "text": "Cry: Armor 2", "locale": "en" }));
    let FaceAnswer::Rich { text } = answer else {
        panic!("rich text")
    };
    assert!(matches!(&text.spans[0], Span::Keyword { entry, .. } if entry.id == "Cry"));
    assert_eq!(text.full, "Cry: Armor 2");
}

#[test]
fn a_word_diff_counts_in_utf16_units() {
    let FaceAnswer::Diff { added, removed } =
        call(json!({ "call": "wordDiff", "before": "Deal 3 damage.", "after": "Deal 4 damage." }))
    else {
        panic!("a diff")
    };
    assert_eq!((added[0].start, added[0].end, removed[0].start), (5, 6, 5));
}

fn a_view() -> jackioh_engine::wire::PlayerView {
    ready();
    let deck: Vec<String> = (1..=25).map(|n| format!("core-{n:03}")).collect();
    let state = jackioh_engine::create_game(&jackioh_engine::CreateGameOptions {
        seed: "face-test".to_string(),
        decks: (deck.clone(), deck),
        catalog: None,
        handicaps: None,
        dealt: None,
        last_boards: None,
        glitch_boards: None,
        sandbox: None,
        deck_marks: None,
        win_rates: None,
        deck_sets: None,
        format: None,
    });
    let state = jackioh_engine::begin_game(&state).state;
    jackioh_engine::view_for(&state, PlayerId::P1)
}

#[test]
fn a_view_gives_a_face_to_each_card_it_lists_and_none_to_a_card_it_hides() {
    let view = a_view();
    let FaceAnswer::Faces { faces } = apply(&FaceCall::View {
        view: Box::new(view.clone()),
        locale: Locale::En,
    }) else {
        panic!("faces")
    };
    let hand = match &view.you.hand {
        jackioh_engine::wire::HandView::Cards(cards) => cards,
        other => panic!("the viewer sees their own hand, got {other:?}"),
    };
    assert!(!hand.is_empty());
    for card in hand {
        let face = faces
            .get(&card.instance_id)
            .unwrap_or_else(|| panic!("a face for {}", card.instance_id));
        assert_eq!(face.def_id, card.def_id);
        assert!(face.in_play);
        assert!(
            face.badges
                .iter()
                .all(|badge| serde_json::to_value(badge.kind).unwrap() != "created")
        );
    }
    assert!(matches!(
        view.opponent.hand,
        jackioh_engine::wire::HandView::Count { .. }
    ));
    assert_eq!(faces.len(), hand.len());
}

#[test]
fn a_card_the_view_names_has_a_face_unless_it_is_the_sentinel() {
    let view = a_view();
    let named = |def_id: &str| {
        apply(&FaceCall::Named {
            view: Box::new(view.clone()),
            named: jackioh_shared::face::NamedCard {
                def_id: def_id.to_string(),
                radiant: false,
                instance_id: None,
                cost: Some(2),
            },
            locale: Locale::En,
        })
    };
    assert!(matches!(named("hidden"), FaceAnswer::NoFace));
    assert!(matches!(named(""), FaceAnswer::NoFace));
    let FaceAnswer::Face { face } = named("core-020") else {
        panic!("a face")
    };
    assert_eq!(
        (face.name.as_str(), face.cost.text.as_str()),
        ("Pointmaster", "2")
    );
}

#[test]
fn a_name_a_client_cannot_link_is_plain_again_with_its_terms_in_bold() {
    let face = printed("core-015", false, Locale::En);
    let has = |spans: &[Span], kind: &str| {
        flatten(spans).into_iter().any(|span| match span {
            Span::Card { .. } => kind == "card",
            Span::Keyword { entry, .. } => entry.id == kind,
            _ => false,
        })
    };
    assert!(has(&face.text.spans, "card") && !has(&face.text.spans, "Rush"));
    let unlinked = face
        .text
        .unlinked
        .expect("a face that names a card also gives its words with no reference");
    assert!(has(&unlinked, "Rush") && !has(&unlinked, "card"));
    assert_eq!(words(&unlinked), face.text.full);
    assert!(printed("core-020", false, Locale::En).text.unlinked.is_none());
}

// ---- The Stinkyscape balance pass (#3125) ----

fn catalog_def(id: &str) -> jackioh_engine::wire::CardDef {
    ready();
    registered_catalog()
        .get(id)
        .unwrap_or_else(|| panic!("the catalog has no {id}"))
        .clone()
}

/// `ingredients` fused together as the Fuse builds one (R179, R468, R9157001).
fn fused(n: u32, ingredients: &[&jackioh_engine::wire::CardDef]) -> jackioh_engine::wire::CardDef {
    let first = ingredients[0];
    let shared = first
        .tags
        .iter()
        .find(|tag| ingredients.iter().all(|def| def.tags.contains(tag)));
    let mut def = fused_as(n, ingredients, None);
    def.name = format!(
        "Fused {}",
        shared.map_or(first.type_.as_str(), |tag| tag.as_str())
    );
    def.token = true;
    def
}

/// `others` fused into `kept`, which stays itself (R9157000).
fn fused_into(
    n: u32,
    others: &[&jackioh_engine::wire::CardDef],
    kept: &jackioh_engine::wire::CardDef,
) -> jackioh_engine::wire::CardDef {
    let mut ingredients = others.to_vec();
    ingredients.push(kept);
    fused_as(n, &ingredients, Some(others.len()))
}

fn fused_as(
    n: u32,
    ingredients: &[&jackioh_engine::wire::CardDef],
    kept: Option<usize>,
) -> jackioh_engine::wire::CardDef {
    let spelled: Vec<String> = ingredients
        .iter()
        .enumerate()
        .map(|(at, def)| {
            let name = if def.ingredients.is_some() {
                format!("({})", def.id)
            } else {
                def.id.clone()
            };
            if kept == Some(at) {
                format!("{name}!")
            } else {
                name
            }
        })
        .collect();
    let mut def = ingredients[kept.unwrap_or(0)].clone();
    def.id = format!("t-{n}:{}", spelled.join("+"));
    def.index = def.id.clone();
    def.ingredients = Some(
        ingredients
            .iter()
            .enumerate()
            .map(|(at, def)| jackioh_engine::wire::FusedIngredient {
                def_id: def.id.clone(),
                radiant: None,
                kept: (kept == Some(at)).then_some(true),
            })
            .collect(),
    );
    def
}

/// A fused definition as a face source (R243).
fn face_of_def(
    def: &jackioh_engine::wire::CardDef,
    radiant: bool,
    locale: Locale,
    extra: Value,
) -> FaceModel {
    ready();
    let mut source = json!({
        "defId": def.id,
        "def": serde_json::to_value(def).expect("a definition"),
        "radiant": radiant,
    });
    for (key, value) in extra.as_object().expect("an object") {
        source[key] = value.clone();
    }
    face_of(call(
        json!({ "call": "card", "locale": locale_name(locale), "source": source }),
    ))
}

const HULL: &str = jackioh_shared::face::fused::DORMANT_STARSHIP_ID;
const MINER: &str = "stinkyscape-062";
const BEAM: &str = "stinkyscape-050";

#[test]
fn r3045000_the_hull_and_its_name_are_the_catalogs() {
    let hull = catalog_def(HULL);
    assert_eq!(hull.name, jackioh_shared::face::fused::DORMANT_STARSHIP_NAME);
}

#[test]
fn r3045000_a_starship_keeps_the_hulls_name_in_english() {
    let hull = catalog_def(HULL);
    let once = fused_into(1, &[&catalog_def(MINER)], &hull);
    let twice = fused_into(2, &[&catalog_def(BEAM)], &once);
    let pieces = json!([{ "defId": MINER, "radiant": false }, { "defId": BEAM, "radiant": false }]);
    for def in [&once, &twice] {
        let dormant = face_of_def(
            def,
            false,
            Locale::En,
            json!({ "inPlay": { "starship": { "pieces": 2, "name": null, "list": pieces } } }),
        );
        assert_eq!(dormant.name, "Dormant Starship");
        assert!(dormant.starship.as_ref().is_some_and(|ship| !ship.launched));
        let launched = face_of_def(
            def,
            false,
            Locale::En,
            json!({ "inPlay": { "starship": { "pieces": 2, "name": "Ember of Departure", "list": pieces } } }),
        );
        assert_eq!(launched.name, "Ember of Departure");
        assert!(launched.starship.as_ref().is_some_and(|ship| ship.launched));
        assert_eq!(
            face_of_def(def, false, Locale::En, json!({ "inPlay": {} })).name,
            "Dormant Starship"
        );
        assert_eq!(
            face_of_def(def, true, Locale::En, json!({})).name,
            "Dormant Starship"
        );
    }
}

#[test]
fn r3045000_a_view_that_says_starship_names_even_a_definition_that_hides_its_pieces() {
    let hull = catalog_def(HULL);
    let once = fused_into(1, &[&catalog_def(MINER)], &hull);
    let mut hidden = fused_into(2, &[&catalog_def(BEAM)], &once);
    hidden.id = format!("t-9:#0123456789abcdef!{HULL}");
    hidden.ingredients = Some(vec![
        jackioh_engine::wire::FusedIngredient {
            def_id: format!("t-8:#fedcba9876543210!{HULL}"),
            radiant: None,
            kept: Some(true),
        },
        jackioh_engine::wire::FusedIngredient {
            def_id: BEAM.to_string(),
            radiant: None,
            kept: None,
        },
    ]);
    let in_view = face_of_def(
        &hidden,
        false,
        Locale::En,
        json!({ "inPlay": { "starship": { "pieces": 2, "name": null } } }),
    );
    assert_eq!(in_view.name, "Dormant Starship");
    // R9157000: the digest names the card it still is.
    let unseen = face_of_def(&hidden, false, Locale::En, json!({ "inPlay": {} }));
    assert_eq!(unseen.name, "Dormant Starship");
}

#[test]
fn r3045000_the_hull_itself_and_a_card_fused_together_are_named_as_the_engine_names_them() {
    let hull = catalog_def(HULL);
    assert_eq!(
        face_of_def(&hull, false, Locale::En, json!({ "inPlay": {} })).name,
        "Dormant Starship"
    );
    let joined = fused(3, &[&catalog_def("core-011"), &catalog_def("core-020")]);
    assert_eq!(
        face_of_def(&joined, false, Locale::En, json!({ "inPlay": {} })).name,
        "Fused Human"
    );
    assert_eq!(printed("core-020", false, Locale::En).name, "Pointmaster");
}

/// R3941002: a fused face prints its parts' keyword lines as one at its head, once each, in R4747000's order.
#[test]
fn r3941002_a_fused_face_prints_its_ingredients_keyword_lines_as_one() {
    let parts = ["core-011", "traininggrounds-041", "core-003"].map(catalog_def);
    let mut def = fused(4, &[&parts[0], &parts[1], &parts[2]]);
    def.base.text = parts
        .iter()
        .map(|part| part.base.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(
        face_of_def(&def, false, Locale::En, json!({})).text.full,
        "Can't attack, Can't Defend, Rush, Taunt, First Strike, Divine Shield, Reborn\nCry: Destroy an enemy non-Human Unit."
    );
    assert_eq!(
        printed("core-003", false, Locale::En).text.full,
        "Can't attack, Can't Defend, Taunt, Divine Shield, Reborn"
    );
}

#[test]
fn r3045000_a_chinese_face_names_a_fused_dormant_starship_for_the_hull_in_chinese() {
    let hull = catalog_def(HULL);
    let once = fused_into(1, &[&catalog_def(MINER)], &hull);
    let twice = fused_into(2, &[&catalog_def(BEAM)], &once);
    let hull_zh = printed(HULL, false, Locale::ZhCn).name;
    assert_ne!(hull_zh, "Dormant Starship");
    for def in [&once, &twice] {
        let dormant = face_of_def(
            def,
            false,
            Locale::En,
            json!({ "chinese": true, "inPlay": { "starship": { "pieces": 2, "name": null } } }),
        );
        assert_eq!(dormant.name, hull_zh);
        assert_eq!(dormant.english_name.as_deref(), Some("Dormant Starship"));
        let launched = face_of_def(
            def,
            false,
            Locale::En,
            json!({ "chinese": true, "inPlay": { "starship": { "pieces": 2, "name": "Ember of Departure" } } }),
        );
        assert_eq!(launched.name, "Ember of Departure");
        assert_eq!(
            face_of_def(def, false, Locale::En, json!({ "chinese": true, "inPlay": {} })).name,
            hull_zh
        );
    }
    let first = face_of_def(&once, false, Locale::ZhCn, json!({ "inPlay": {} }));
    let parts = [
        printed(HULL, false, Locale::ZhCn),
        printed(MINER, false, Locale::ZhCn),
    ];
    assert_eq!(
        first.text.full,
        format!("{}\n{}", parts[1].text.full, parts[0].text.full)
    );
    let both = fused(3, &[&catalog_def("core-011"), &catalog_def("core-020")]);
    let joined = face_of_def(&both, false, Locale::ZhCn, json!({ "inPlay": {} }));
    assert_eq!(
        joined.name, "融合人类",
        "R9157001: 融合 and the shared tag's word"
    );
    let equipped = fused_into(4, &[&catalog_def(BEAM)], &catalog_def("core-020"));
    assert_eq!(
        face_of_def(&equipped, false, Locale::ZhCn, json!({ "inPlay": {} })).name,
        printed("core-020", false, Locale::ZhCn).name
    );
}

#[test]
fn r3038000_r3039000_the_starship_and_dormant_rules_say_what_the_spec_says() {
    use jackioh_shared::face::glossary::entry;
    let starship = entry("Starship").expect("the Starship term");
    assert_eq!(
        starship.rule,
        "A tag: your Starship, Dormant or launched, built from the Starship Pieces fused into it. Every Starship has Flying and Ranged"
    );
    let dormant = entry("Dormant").expect("the Dormant term");
    assert!(
        dormant
            .rule
            .ends_with("and its auras and triggers are off. An awakened card is never Dormant again"),
        "{}",
        dormant.rule
    );
}

#[test]
fn r3134002_start_of_game_is_no_term_so_no_card_prints_it_as_one() {
    use jackioh_shared::face::glossary::{entry, terms_in};
    assert!(entry("Start of game").is_none());
    let text: Vec<char> = "Start of game: gain a power".chars().collect();
    assert!(terms_in(&text).is_empty());
    assert!(jackioh_shared::face::glossary::row_of("Start of game").is_none());
}

#[test]
fn r5721000_cant_be_attacked_is_no_term_in_either_locale() {
    use jackioh_shared::face::glossary::{entry, row_of, terms_in};
    // Evasive replaced it (R3543002): neither locale's glossary names it.
    assert!(entry("Can't be attacked").is_none());
    assert!(row_of("Can't be attacked").is_none());
    let text: Vec<char> = "Can't be attacked".chars().collect();
    assert!(terms_in(&text).is_empty());
    // No catalog face in either locale bolds the words as a term.
    ready();
    for (id, _) in registered_catalog() {
        // Glitch's words are corrupted (`face/glitch.rs`).
        if id == jackioh_engine::config::GLITCH_DEF_ID {
            continue;
        }
        for radiant in [false, true] {
            for locale in [Locale::En, Locale::ZhCn] {
                let face = printed(id, radiant, locale);
                let terms: Vec<&str> = flatten(&face.text.spans)
                    .into_iter()
                    .filter_map(|span| match span {
                        Span::Keyword { entry, .. } => Some(entry.id.as_str()),
                        _ => None,
                    })
                    .collect();
                assert!(!terms.contains(&"Can't be attacked"), "{id} {radiant} {locale:?}");
            }
        }
    }
}

#[test]
fn r3134001_the_faces_the_balance_pass_put_over_the_limit_clamp() {
    use jackioh_shared::face::{data::ShortForm, short::short_form_of};
    // R3134001's Radiant Cry and Aura.
    let both = [
        "classicplus-037",
        "meditative-020",
        "meditative-040",
        "meditative-054",
        "meditativeplus-022",
    ];
    let written =
        |id: &str, radiant: bool| matches!(short_form_of(id, radiant), Some(ShortForm::Written { .. }));
    for id in both {
        for radiant in [false, true] {
            assert!(written(id, radiant), "{id} {radiant}");
        }
    }
    // R8716000: shorter words fit #65's base face and M #81 whole.
    assert!(written("core-065", true));
    assert_eq!(short_form_of("core-065", false), None);
    assert_eq!(short_form_of("meditative-081", false), None);
    // R5038000: Core #89's base face fits whole, and since issue #10232 (R10232006) its Radiant face too.
    assert_eq!(short_form_of("core-089", false), None);
    assert_eq!(short_form_of("core-089", true), None);
    assert_eq!(short_form_of("meditative-009", true), None);
    assert_eq!(short_form_of("meditative-009", false), None);
    assert!(written("classic-028", false));
    assert!(written("classic-028", true));
    // Silly Silas: the base face fits; the Radiant face prints written words.
    assert_eq!(short_form_of("core-052", false), None);
    assert!(written("core-052", true));
    assert_eq!(short_form_of("traininggrounds-038", true), None);
}

#[test]
fn r3337001_an_anomaly_found_holding_a_board_names_it() {
    const ANOMALY_FOUND: &str = "stinkyscape-t-anomaly-found";
    let held = in_play(
        ANOMALY_FOUND,
        false,
        Locale::En,
        json!({ "inPlay": { "label": "WH" } }),
    );
    assert_eq!(
        held.anomaly.as_deref(),
        Some("WH"),
        "its art draws the board it holds"
    );
    let rich = in_play(
        ANOMALY_FOUND,
        true,
        Locale::En,
        json!({ "inPlay": { "label": "FO" } }),
    );
    assert_eq!(rich.anomaly.as_deref(), Some("FO"));
    assert_eq!(
        printed(ANOMALY_FOUND, false, Locale::En).anomaly,
        None,
        "a printed face holds none"
    );
    assert_eq!(
        in_play(ANOMALY_FOUND, false, Locale::En, json!({})).anomaly,
        None,
        "nor one that holds no board (an opponent's, R202)"
    );
    let other = in_play(
        "stinkyscape-166",
        false,
        Locale::En,
        json!({ "inPlay": { "label": "WH" } }),
    );
    assert_eq!(other.anomaly, None);
}

#[test]
fn r3556000_a_dormant_field_spell_in_the_backrow_wears_its_countdown() {
    use jackioh_engine::testkit::scenario;
    use jackioh_shared::face::live::{LiveCard, view_faces};
    use jackioh_shared::face::words::Words;

    jackioh_cards::register_all();
    let mut built = scenario(json!({
        "seed": "r3556000-face",
        "active": "p1",
        "p1": { "hand": ["stinkyscapeplus-062"], "library": ["core-005", "core-005"] },
        "p2": { "library": ["core-005", "core-005"] },
    }));
    built.play("stinkyscapeplus-062", json!({ "zone": 1 }));
    let state = built.state().clone();
    let view = jackioh_engine::view_for(&state, PlayerId::P1);
    let backrow = view
        .you
        .backrow
        .iter()
        .flatten()
        .find_map(|entry| match entry {
            jackioh_engine::wire::BackrowView::Public(public) => Some(public.clone()),
            _ => None,
        })
        .expect("the Projector stands face-up in lane 1");
    assert_eq!(backrow.def_id, "stinkyscapeplus-062");
    let live = LiveCard::from_backrow(&jackioh_engine::wire::BackrowView::Public(backrow))
        .expect("a face-up backrow card");
    assert_eq!(
        live.slumber,
        Some(jackioh_engine::state::Slumber { turns: Some(2) }),
        "LiveCard carries the countdown off the backrow view (2 turns on the base face since issue #4665)"
    );
    let faces = view_faces(Words::new(Locale::En), &view);
    let face = faces.get(&live.instance_id).expect("a face for the Projector");
    assert!(
        face.badges.iter().any(|badge| {
            serde_json::to_value(badge.kind)
                .unwrap()
                .as_str()
                .is_some_and(|kind| kind == "dormant")
        }),
        "its face wears the dormant badge"
    );
}

// ---- The view's cards and the face's facts (#3513) ----

fn pile_card(value: Value) -> jackioh_engine::wire::CardView {
    serde_json::from_value(value).expect("a card view")
}

fn named(
    def_id: &str,
    radiant: bool,
    instance_id: Option<&str>,
    cost: Option<i32>,
) -> jackioh_shared::face::NamedCard {
    jackioh_shared::face::NamedCard {
        def_id: def_id.to_string(),
        radiant,
        instance_id: instance_id.map(str::to_string),
        cost,
    }
}

fn named_face(view: &jackioh_engine::wire::PlayerView, named: jackioh_shared::face::NamedCard) -> FaceModel {
    face_of(apply(&FaceCall::Named {
        view: Box::new(view.clone()),
        named,
        locale: Locale::En,
    }))
}

fn view_faces(view: jackioh_engine::wire::PlayerView) -> indexmap::IndexMap<String, FaceModel> {
    let FaceAnswer::Faces { faces } = apply(&FaceCall::View {
        view: Box::new(view),
        locale: Locale::En,
    }) else {
        panic!("faces")
    };
    faces
}

/// R243: an event's card the view lists draws as it stands, at its cost; one listed nowhere, its definition.
#[test]
fn r243_a_named_card_the_view_lists_is_drawn_as_it_stands() {
    let view = a_view();
    let jackioh_engine::wire::HandView::Cards(hand) = &view.you.hand else {
        panic!("the viewer sees their own hand")
    };
    let card = hand
        .iter()
        .find(|card| {
            matches!(
                catalog_def(&card.def_id).cost,
                jackioh_engine::wire::CardCost::Fixed(_)
            )
        })
        .expect("a hand card of a fixed cost");
    let listed = named_face(
        &view,
        named(&card.def_id, false, Some(&card.instance_id), Some(99)),
    );
    assert_eq!(listed.cost.text, card.cost.to_string());
    let unlisted = named_face(&view, named("core-020", true, None, Some(5)));
    assert_eq!(
        (
            unlisted.def_id.as_str(),
            unlisted.radiant,
            unlisted.in_play,
            unlisted.cost.text.as_str()
        ),
        ("core-020", true, true, "5")
    );
}

/// R3045000, R243: a fused Dormant Starship an event names, absent from the view, is named for its hull.
#[test]
fn r3045000_a_named_fused_starship_the_view_only_defines_is_named_for_its_hull() {
    let mut view = a_view();
    let ship = fused_into(31, &[&catalog_def(MINER)], &catalog_def(HULL));
    view.defs = Some([(ship.id.clone(), ship.clone())].into_iter().collect());
    assert_eq!(
        named_face(&view, named(&ship.id, false, None, None)).name,
        "Dormant Starship"
    );
}

/// #2437, R2179001: a Temporary card the view lists outside a hand carries no count.
#[test]
fn r2179001_a_temporary_card_outside_a_hand_shows_no_count() {
    let mut view = a_view();
    view.you.graveyard.push(pile_card(json!({
        "instanceId": "g1",
        "defId": "meditative-022-1",
        "radiant": false,
        "cost": 1,
        "keywords": [{ "kind": "Temporary", "n": 2 }],
    })));
    assert_eq!(
        named_face(&view, named("meditative-022-1", false, Some("g1"), None)).temporary,
        None
    );
    assert_eq!(view_faces(view)["g1"].temporary, None);
}

/// #2437, R2179001: in its owner's hand a Temporary card shows its count, a plain Temporary's 1.
#[test]
fn r2179001_a_temporary_card_in_hand_shows_its_count() {
    let face = in_play(
        "meditative-022-1",
        false,
        Locale::En,
        json!({ "inPlay": { "inHand": true } }),
    );
    assert_eq!(face.temporary, Some(1));
}

/// R97: a card the view lists under the hidden sentinel, or under no id, has no face.
#[test]
fn r97_a_listed_card_under_the_sentinel_or_no_id_has_no_face() {
    let mut view = a_view();
    for (instance, def) in [("r1", "hidden"), ("r2", "")] {
        view.opponent.resolving.push(pile_card(json!({
            "instanceId": instance,
            "defId": def,
            "radiant": false,
            "cost": 0,
        })));
    }
    let faces = view_faces(view);
    assert!(!faces.contains_key("r1") && !faces.contains_key("r2"));
}

/// R43, R243: a Heroic Power in a pile with no power on it prints the power its hero rolled.
#[test]
fn r43_a_heroic_power_off_the_field_reads_its_rolled_power_off_the_heros_list() {
    let mut view = a_view();
    view.you.graveyard.push(pile_card(json!({
        "instanceId": "h98",
        "defId": "core-098",
        "radiant": false,
        "cost": 3,
    })));
    let unrolled = view_faces(view.clone())["h98"].text.full.clone();
    view.you.hero.powers.push(
        serde_json::from_value(json!({
            "instanceId": "h98",
            "defId": "core-098",
            "name": "recruit",
            "title": "Recruit",
            "x": 3,
            "usedThisTurn": false,
        }))
        .expect("a hero's power"),
    );
    let rolled = view_faces(view)["h98"].text.full.clone();
    assert!(rolled.contains("Recruit a permanent"), "{rolled}");
    assert_ne!(rolled, unrolled);
}

/// R280, R1301: a Chinese card's preview labels in play are its template's Chinese.
#[test]
fn r1301_a_chinese_cards_preview_labels_are_its_templates_chinese() {
    let face = in_play(
        "core-022",
        false,
        Locale::En,
        json!({ "chinese": true, "inPlay": { "preview": [{ "label": "remember it", "value": 2 }] } }),
    );
    let labels: Vec<&str> = face.values.iter().map(|value| value.label.as_str()).collect();
    assert_eq!(labels, vec!["记住它"]);
}

/// Issue #170: Glitch's gem prints its glyphs, never a number.
#[test]
fn glitchs_gem_prints_its_glyphs() {
    let face = printed("classic-t-glitch", false, Locale::En);
    assert_eq!(face.cost.text, jackioh_shared::face::glitch::glitch_words().cost);
}

/// MD-B15, R923: in play a card's tags are the view's, a granted tag included.
#[test]
fn r923_in_play_the_views_tags_are_the_cards() {
    assert!(
        printed("core-022", false, Locale::En).tags.is_empty(),
        "PREMISE: the catalog's Carnivorous Cube has no tag"
    );
    let face = in_play("core-022", false, Locale::En, json!({ "tags": ["Human"] }));
    assert_eq!(face.tags, vec![jackioh_engine::wire::Tag::Human]);
}

/// R279: a face mentions each card its text names other than itself, once.
#[test]
fn r279_a_text_mentions_the_cards_it_names() {
    let face = printed("core-015", false, Locale::En);
    let mentioned: Vec<&str> = face
        .mentions
        .iter()
        .map(|mention| mention.def_id.as_str())
        .collect();
    assert_eq!(mentioned, vec!["core-t-rush"]);
}

/// R243: a card in play the view gives no keywords of its own gains none.
#[test]
fn r243_a_card_in_play_with_no_keywords_of_its_own_gains_none() {
    let face = in_play(
        "core-020",
        false,
        Locale::En,
        json!({ "inPlay": { "vanilla": true } }),
    );
    assert!(face.gained.is_empty(), "{:?}", face.gained);
}

/// R1848000: a unit Frozen forever says so; one the view does not say it of does not.
#[test]
fn r1848000_a_unit_frozen_forever_says_so() {
    assert!(
        in_play(
            "core-008",
            false,
            Locale::En,
            json!({ "inPlay": { "frozenForever": true } })
        )
        .frozen_forever
    );
    assert!(!in_play("core-008", false, Locale::En, json!({})).frozen_forever);
}

/// A face shortens only the text it prints; only a clamped form clamps.
#[test]
fn a_short_form_is_the_printed_texts_and_only_a_clamped_one_clamps() {
    assert!(
        printed("core-093", false, Locale::En).has_short_form,
        "PREMISE: core-093's base face has a short form"
    );
    let vanilla = in_play(
        "core-093",
        false,
        Locale::En,
        json!({ "inPlay": { "vanilla": true } }),
    );
    assert!(!vanilla.has_short_form);
    assert!(printed("stinkyscape-116", false, Locale::En).clamp);
    assert!(!printed("core-065", false, Locale::En).clamp);
    assert!(!printed("core-020", false, Locale::En).clamp);
}

/// R3941001: a face over the limit prints written words beside its whole text, in the collection and in play.
/// A Radiant face marks what its base face lacks (R277); a tuned face prints its whole text (R386).
#[test]
fn r3941001_a_written_face_prints_its_words_filled_and_keeps_its_whole_text() {
    let face = printed("meditativeplus-022", false, Locale::En);
    assert!(face.has_short_form && !face.clamp);
    assert_eq!(
        face.short.as_ref().map(|short| short.full.as_str()),
        Some(
            "Cry: Add a random embiggen card.\n\
             Aura: Embiggened versions cost their normal price. Any card may be played Radiant for (2) more."
        )
    );
    assert!(
        face.text
            .full
            .starts_with("Cry: Add a random embiggen card to your hand."),
        "{}",
        face.text.full
    );
    let played = in_play("meditativeplus-022", false, Locale::En, json!({}));
    assert_eq!(
        played.short.map(|short| short.full),
        face.short.map(|short| short.full)
    );
    let radiant = printed("stinkyscapeplus-157", true, Locale::En);
    let spans = radiant.short.expect("a written Radiant face").spans;
    assert!(
        marked(&spans).iter().any(|mark| mark.contains("Radiant")),
        "{spans:?}"
    );
}

/// R3941001: a face's written words are its catalog text's, so other text under the same id clamps as it did.
#[test]
fn r3941001_an_older_text_of_a_written_face_clamps() {
    let mut older = catalog_def("meditativeplus-022");
    older.base.text = format!("{} Older.", older.base.text);
    let face = face_of_def(&older, false, Locale::En, json!({}));
    assert!(face.clamp && face.short.is_none());
    assert!(
        face_of_def(&catalog_def("meditativeplus-022"), false, Locale::En, json!({}))
            .short
            .is_some()
    );
}

/// R3941001: a face printed in Chinese whose written form has no Chinese words of its own clamps, as it did.
#[test]
fn r3941001_a_chinese_face_without_written_words_clamps() {
    let face = printed("meditativeplus-022", false, Locale::ZhCn);
    assert!(face.has_short_form && face.clamp && face.short.is_none());
}

/// R3941001: a written face prints only the numbers it declares, the view filling each, in either language.
#[test]
fn r3941001_every_written_face_names_only_its_faces_numbers() {
    use jackioh_shared::face::data::{SHORT_FORMS, ShortForm};
    ready();
    let keys = |text: &str| -> Vec<String> {
        let mut out: Vec<String> = text
            .split('{')
            .skip(1)
            .filter_map(|rest| rest.split(['}', '|']).next())
            .map(str::to_string)
            .collect();
        out.sort();
        out.dedup();
        out
    };
    let mut written = 0;
    for (id, (base, radiant)) in SHORT_FORMS {
        let def = registered_catalog()
            .get(*id)
            .unwrap_or_else(|| panic!("{id} is in the catalog"));
        for (form, face) in [(base, &def.base), (radiant, &def.radiant)] {
            let Some(ShortForm::Written { en, zh, .. }) = form else {
                continue;
            };
            written += 1;
            let declared = keys(&face.text);
            for words in std::iter::once(*en).chain(*zh) {
                let named = keys(words);
                assert!(
                    named.iter().all(|key| declared.contains(key)),
                    "{id}: {named:?} not all in {declared:?}"
                );
            }
        }
    }
    assert!(written > 0, "PREMISE: some face has written words");
}

/// R3941001: written words state no keyword number, and no Cry, Death, Activate, Overload or Float, that
/// their whole text does not (issue #9280 changed five cards whose written words still said the old text).
#[test]
fn r3941001_written_words_name_no_keyword_or_number_their_whole_text_lacks() {
    use jackioh_shared::face::data::{SHORT_FORMS, ShortForm};
    const NUMBERED: [&str; 4] = ["Tribute", "Activate", "Lucky", "Overload"];
    const NAMED: [&str; 5] = ["Cry", "Death", "Activate", "Overload", "Float"];
    let words_of = |text: &str| -> Vec<String> {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_string)
            .collect()
    };
    let numbered = |text: &str| -> Vec<(String, String)> {
        words_of(text)
            .windows(2)
            .filter(|pair| NUMBERED.contains(&pair[0].as_str()) && pair[1].parse::<u32>().is_ok())
            .map(|pair| (pair[0].clone(), pair[1].clone()))
            .collect()
    };
    ready();
    let mut stale = Vec::new();
    for (id, (base, radiant)) in SHORT_FORMS {
        let def = registered_catalog()
            .get(*id)
            .unwrap_or_else(|| panic!("{id} is in the catalog"));
        for (form, face) in [(base, &def.base), (radiant, &def.radiant)] {
            let Some(ShortForm::Written { en, .. }) = form else {
                continue;
            };
            let (whole_words, whole_numbers) = (words_of(&face.text), numbered(&face.text));
            for (keyword, n) in numbered(en) {
                if !whole_numbers.contains(&(keyword.clone(), n.clone())) {
                    stale.push(format!("{id}: {keyword} {n}"));
                }
            }
            for word in words_of(en) {
                if NAMED.contains(&word.as_str()) && !whole_words.contains(&word) {
                    stale.push(format!("{id}: {word}"));
                }
            }
        }
    }
    assert!(
        stale.is_empty(),
        "written words say what the card no longer does: {stale:#?}"
    );
}

/// R5038000: written words keep "While this is in your <zone>: …" word for word (C+ #37 Wardrum, M #87
/// Tatches the Totem); with no colon after the zone it is an aura.
#[test]
fn r5038000_written_words_keep_a_while_in_your_trigger_line_whole() {
    use jackioh_shared::face::data::{SHORT_FORMS, ShortForm};
    const OPENING: &str = "While this is in your ";
    let trigger = |line: &str| {
        line.strip_prefix(OPENING)
            .and_then(|rest| rest.split_once(':'))
            .is_some_and(|(zone, _)| !zone.contains(','))
    };
    assert!(trigger(
        "While this is in your hand or deck: After you play 3 non-Units in a turn, summon this."
    ));
    assert!(!trigger("While this is in your hand, it costs (1) less."));
    ready();
    let mut kept = Vec::new();
    for (id, (base, radiant)) in SHORT_FORMS {
        let def = registered_catalog()
            .get(*id)
            .unwrap_or_else(|| panic!("{id} is in the catalog"));
        for (form, face) in [(base, &def.base), (radiant, &def.radiant)] {
            let Some(ShortForm::Written { en, .. }) = form else {
                continue;
            };
            for line in face.text.lines().filter(|line| trigger(line)) {
                assert!(
                    en.lines().any(|own| own == line),
                    "{id}: {en:?} rewords or drops {line:?}"
                );
                kept.push(*id);
            }
        }
    }
    assert_eq!(
        kept.iter().filter(|id| **id == "classicplus-037").count(),
        2,
        "PREMISE: both of Wardrum's written faces hold its deck trigger"
    );
    let tatches = printed("meditative-087", false, Locale::En);
    assert!(!tatches.has_short_form, "Tatches the Totem prints its whole text");
    // Its keyword line first since #7203 (R7203003), then the deck trigger whole.
    assert!(
        tatches
            .text
            .full
            .starts_with("Can't Defend\nWhile this is in your deck: After you play")
    );
    for radiant in [false, true] {
        let wardrum = printed("classicplus-037", radiant, Locale::En)
            .short
            .expect("Wardrum has written words")
            .full;
        assert!(
            wardrum.starts_with(
                "While this is in your hand or deck: After you play 3 non-Units in a turn, summon this.\nEnd of turn: Recast "
            ),
            "{radiant}: {wardrum}"
        );
    }
}

/// R9388000, R10232006: Core #89 feeds on a friendly Token too, so neither face says "non-Token", and without its
/// attack line both print their whole trigger line, no written words.
#[test]
fn r9388000_r10232006_corpse_eaters_faces_print_their_whole_trigger_and_no_non_token() {
    for (locale, trigger, skips) in [
        (
            Locale::En,
            "While this is in your hand: When a friendly Unit dies, gain 2 times its Attack and Health.",
            "non-Token",
        ),
        (
            Locale::ZhCn,
            "当这张牌在你的手牌中时：当一个友方单位死亡时，这张牌获得其2倍的攻击力和生命值。",
            "非衍生物",
        ),
    ] {
        for radiant in [false, true] {
            let face = printed("core-089", radiant, locale);
            assert!(!face.has_short_form && !face.clamp, "{locale:?} {radiant}");
            assert!(
                !face.text.full.contains(skips),
                "{locale:?} {radiant}: {}",
                face.text.full
            );
            if radiant {
                assert!(
                    face.text.full.lines().any(|line| line == trigger),
                    "{locale:?}: {}",
                    face.text.full
                );
            }
        }
    }
}

/// R3941001: a written face says what the face does in fewer words, never a rule its whole text lacks.
#[test]
fn r3941001_written_words_describe_their_cards_effect_honestly() {
    // S+ #61.1 Shawarma Law: a Unit eats at most three, so no fourth Shawarma freezes it (R4154302).
    for radiant in [false, true] {
        let face = printed("stinkyscapeplus-061-1", radiant, Locale::En);
        let short = face.short.expect("Shawarma Law has written words").full;
        assert!(
            short.contains("no more"),
            "Shawarma Law (radiant: {radiant}) must say the Units stop at three, got: {short}"
        );
        assert!(
            !short.contains("Freeze"),
            "Shawarma Law (radiant: {radiant}) must not promise a Freeze, got: {short}"
        );
    }

    // S+ #55 Thorium Reactor: blows up on hit; only its own Activate discard skips the roll.
    for radiant in [false, true] {
        let face = printed("stinkyscapeplus-055", radiant, Locale::En);
        let short = face.short.expect("Thorium Reactor has written words").full;
        assert!(
            short.contains("blow up"),
            "Thorium Reactor (radiant: {radiant}) must state blow up outcome, got: {short}"
        );
        assert!(
            short.contains("Activate: Discard a Thorium: skip it"),
            "Thorium Reactor (radiant: {radiant}) must state Activate skip condition, got: {short}"
        );
        assert!(
            !short.contains("unless you discarded a Thorium"),
            "Thorium Reactor (radiant: {radiant}) must not imply external discards count, got: {short}"
        );
    }

    // IA #235 The Prime Generator (Radiant): its death summons a Radiant Iteration Two (#9556).
    let generator = printed("infiniteassault-235", true, Locale::En);
    let generator_short = generator
        .short
        .expect("The Prime Generator radiant has written words")
        .full;
    assert!(
        generator_short.contains("a Radiant Iteration Two"),
        "The Prime Generator radiant must say the Iteration Two is Radiant, got: {generator_short}"
    );
    let generator_text = generator.text.full;
    assert!(
        generator_text.contains("a Radiant The Prime Generator, Iteration Two"),
        "The Prime Generator radiant's whole text must say it too, got: {generator_text}"
    );

    // S+ #123 Oct: allies share one single nullification pool per card (R3550004), not 'their first'.
    let oct_base = printed("stinkyscapeplus-123", false, Locale::En);
    let oct_short = oct_base.short.expect("Oct base has written words").full;
    assert!(
        oct_short.contains("Allies ignore the first"),
        "Oct base must state shared pool ('the first'), got: {oct_short}"
    );
    assert!(
        !oct_short.contains("their first"),
        "Oct base must not suggest separate per-ally pools ('their first'), got: {oct_short}"
    );

    // C+ #34 Memory Leak: locks only after a Unit or Field Spell is played, not Traps.
    let leak_base = printed("classicplus-034", false, Locale::En);
    assert!(leak_base.short.is_none(), "Memory Leak base fits whole");
    let leak_text = leak_base.text.full;
    assert!(
        leak_text.contains("Unit or Field Spell"),
        "Memory Leak base must specify Unit or Field Spell, got: {leak_text}"
    );

    // S #39 The Narcor Project (Radiant): either Narcor each turn, and no Activate since #9131.
    let narcor_radiant = printed("stinkyscape-039", true, Locale::En);
    let narcor_short = narcor_radiant
        .short
        .expect("The Narcor Project radiant has written words")
        .full;
    assert!(
        narcor_short.contains("Gain a Narcor, or a Red Narcor (20%)."),
        "The Narcor Project radiant must name either Narcor and the Red one's chance, got: {narcor_short}"
    );
    assert!(
        !narcor_short.contains("Activate"),
        "The Narcor Project radiant has no Activate, got: {narcor_short}"
    );
}

/// SPEC §6.1 R4747000: arriving keywords sort into the fixed order; line, `keywords` and `keywordWords` pair
/// up.
fn r4747000_def_with_line(text: &str) -> Value {
    ready();
    let def = registered_catalog().get("core-003").expect("core-003").clone();
    let mut def = serde_json::to_value(def).expect("a def serializes");
    def["base"]["text"] = Value::from(text);
    def["radiant"]["text"] = Value::from(text);
    // `keywords` keeps arrival order; only the line is fixed, as the catalog rewrite writes it.
    let keywords = json!([{"kind": "Ranged"}, {"kind": "Flying"}, {"kind": "Can't Defend"}]);
    def["base"]["keywords"] = keywords.clone();
    def["radiant"]["keywords"] = keywords;
    def
}

fn r4747000_face(locale: Locale, text: &str) -> FaceModel {
    face_of(call(json!({
        "call": "card",
        "locale": locale_name(locale),
        "source": {"defId": "r4747000-test", "def": r4747000_def_with_line(text), "radiant": false},
    })))
}

#[test]
fn r4747000_a_face_sorts_arriving_keywords_into_line_order() {
    let face = r4747000_face(Locale::En, "Tribute 2, Can't Defend, Flying, Ranged");
    assert_eq!(face.text.full, "Tribute 2, Can't Defend, Flying, Ranged");
    let kinds: Vec<KeywordKind> = face.keywords.iter().map(Keyword::kind).collect();
    assert_eq!(
        kinds,
        vec![KeywordKind::CantDefend, KeywordKind::Flying, KeywordKind::Ranged,]
    );
    assert_eq!(face.keyword_words, vec!["Can't Defend", "Flying", "Ranged"],);
    for (keyword, word) in face.keywords.iter().zip(face.keyword_words.iter()) {
        assert_eq!(word, &keyword_key(keyword));
    }
    let chinese = r4747000_face(Locale::ZhCn, "Tribute 2, Can't Defend, Flying, Ranged");
    let kinds: Vec<KeywordKind> = chinese.keywords.iter().map(Keyword::kind).collect();
    assert_eq!(
        kinds,
        vec![KeywordKind::CantDefend, KeywordKind::Flying, KeywordKind::Ranged,]
    );
    assert_eq!(chinese.keyword_words, vec!["无法守备", "飞行", "远程"]);
    let core = printed("core-003", false, Locale::ZhCn);
    assert_eq!(core.text.full, "无法攻击，无法守备，嘲讽，圣盾，复生");
    assert_eq!(
        core.keyword_words,
        vec!["无法攻击", "无法守备", "嘲讽", "圣盾", "复生"],
    );
}

#[test]
fn r4747000_a_gained_keyword_prints_at_its_place_in_the_order() {
    let face = in_play(
        "core-003",
        false,
        Locale::En,
        json!({ "live": { "attack": 1, "health": 1, "maxHealth": 1, "keywords": [{ "kind": "Taunt" }, { "kind": "Flying" }, { "kind": "Divine Shield" }, { "kind": "Reborn" }, { "kind": "Can't Defend" }] }, "inPlay": {} }),
    );
    let kinds: Vec<KeywordKind> = face.keywords.iter().map(Keyword::kind).collect();
    assert_eq!(
        kinds,
        vec![
            KeywordKind::CantDefend,
            KeywordKind::Taunt,
            KeywordKind::Flying,
            KeywordKind::DivineShield,
            KeywordKind::Reborn,
        ]
    );
    assert_eq!(
        face.keyword_words,
        vec!["Can't Defend", "Taunt", "Flying", "Divine Shield", "Reborn"],
    );
    assert_eq!(face.gained_line.full, "Flying");
}

// ---- A fused text's numbers (issue #5049) ----

/// `parts` fused as the Fuse joins them, on `forced`'s faces (R469): the base prints a marked part's Radiant
/// text.
fn fused_text(
    n: u32,
    parts: &[jackioh_engine::wire::CardDef],
    forced: &[bool],
) -> jackioh_engine::wire::CardDef {
    let refs: Vec<&jackioh_engine::wire::CardDef> = parts.iter().collect();
    let mut def = fused(n, &refs);
    def.params = None;
    if let Some(ingredients) = def.ingredients.as_mut() {
        for (ingredient, marked) in ingredients.iter_mut().zip(forced) {
            ingredient.radiant = marked.then_some(true);
        }
    }
    let join = |radiant: bool| {
        parts
            .iter()
            .zip(forced)
            .map(|(part, marked)| {
                if radiant || *marked {
                    part.radiant.text.clone()
                } else {
                    part.base.text.clone()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    def.base.text = join(false);
    def.radiant.text = join(true);
    def
}

fn each_filled(
    parts: &[jackioh_engine::wire::CardDef],
    faces: &[bool],
    values: &[Option<indexmap::IndexMap<String, i32>>],
) -> String {
    use jackioh_engine::wire::{FaceKind, fill_params};
    parts
        .iter()
        .zip(faces)
        .zip(values)
        .map(|((part, radiant), values)| {
            let face = if *radiant {
                FaceKind::Radiant
            } else {
                FaceKind::Base
            };
            fill_params(part, face, values.as_ref())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// R5049000: a fused text's parts each print their own numbers, two declaring one key included (Normal
/// Grape's `amount` 2, Large Grape's 5), never a placeholder: on the fusion's face, as a Smoothie's gained
/// text (R4440006), and on a part's Radiant face (R469).
#[test]
fn r5049000_each_part_of_a_fused_text_prints_its_own_numbers() {
    let parts = [
        "classicplus-065-2",
        "classicplus-065-3",
        "classicplus-059",
        "core-047",
    ]
    .map(catalog_def);
    let none = [None, None, None, None];
    let def = fused_text(5049, &parts, &[false; 4]);
    assert!(
        def.base.text.contains("{amount}"),
        "PREMISE: the Fuse joins the templates"
    );
    let want = each_filled(&parts, &[false; 4], &none);
    for wanted in ["Deal 2 damage", "Deal 5 damage", "Heal your hero 2.", "20"] {
        assert!(want.contains(wanted), "PREMISE: {wanted} in {want}");
    }
    let own = face_of_def(&def, false, Locale::En, json!({ "inPlay": {} }));
    assert_eq!(own.text.full, want);
    let radiant = face_of_def(&def, true, Locale::En, json!({ "inPlay": {} }));
    assert_eq!(radiant.text.full, each_filled(&parts, &[true; 4], &none));
    let first = json!({ "amount": 2, "draw": 1, "discount": 1, "setCost": 0, "heal": 2, "damage": 1 });
    for params in [json!(null), first] {
        let smoothie = in_play(
            "stinkyscapeplus-018",
            false,
            Locale::En,
            json!({ "inPlay": { "copies": { "def": def, "radiant": false, "params": params } } }),
        );
        assert!(smoothie.text.full.contains(&want), "{}", smoothie.text.full);
        assert!(!smoothie.text.full.contains('{'), "{}", smoothie.text.full);
    }
    let marked = fused_text(5050, &parts[..2], &[true, false]);
    assert_eq!(
        face_of_def(&marked, false, Locale::En, json!({ "inPlay": {} }))
            .text
            .full,
        each_filled(&parts[..2], &[true, false], &[None, None])
    );
}

/// R5049000: an Upgrade moves a fused key on every part declaring it, each from its own number by its own
/// step (`params::tuned_value`).
#[test]
fn r5049000_a_tuned_key_moves_on_each_part_from_its_own_number() {
    let parts = ["classicplus-065-2", "classicplus-065-3"].map(catalog_def);
    let def = fused_text(5051, &parts, &[false, false]);
    let tuning = json!({ "numbers": { "amount": 1 } });
    let tuned: jackioh_engine::wire::Tuning = serde_json::from_value(tuning.clone()).expect("a tuning");
    let values: Vec<Option<indexmap::IndexMap<String, i32>>> = parts
        .iter()
        .map(|part| {
            Some(
                part.params
                    .iter()
                    .flatten()
                    .map(|param| {
                        let value = jackioh_engine::params::tuned_value(param, false, Some(&tuned));
                        (param.key.clone(), value)
                    })
                    .collect(),
            )
        })
        .collect();
    let want = each_filled(&parts, &[false, false], &values);
    assert!(
        want.contains("Deal 3 damage") && want.contains("Deal 6 damage"),
        "{want}"
    );
    let face = face_of_def(&def, false, Locale::En, json!({ "inPlay": { "tuning": tuning } }));
    assert_eq!(face.text.full, want);
}

/// R5049000: the view's number for a key is its first declaring part's; a later part prints its own.
#[test]
fn r5049000_the_views_number_is_the_first_declarers_and_a_later_one_prints_its_own() {
    let parts = ["classicplus-065-2", "classicplus-065-3"].map(catalog_def);
    let def = fused_text(5054, &parts, &[false, false]);
    let face = face_of_def(
        &def,
        false,
        Locale::En,
        json!({ "inPlay": { "params": { "amount": 9, "draw": 1, "discount": 1, "setCost": 0 } } }),
    );
    assert!(face.text.full.contains("Deal 9 damage"), "{}", face.text.full);
    assert!(face.text.full.contains("Deal 5 damage"), "{}", face.text.full);
    let radiant = face_of_def(
        &def,
        true,
        Locale::En,
        json!({ "inPlay": { "params": { "amount": 9 } } }),
    );
    assert!(
        radiant.text.full.contains("Deal 9 damage") && radiant.text.full.contains("Deal 10 damage"),
        "{}",
        radiant.text.full
    );
}

/// R5049000: a fusion of fusions fills each leaf, the inner read from its id (R179) past the view (R243).
#[test]
fn r5049000_a_fusion_of_fusions_fills_each_leaf() {
    let parts = ["classicplus-065-2", "classicplus-059", "core-047"].map(catalog_def);
    let inner = fused_text(5052, &parts[1..], &[false, false]);
    let mut outer = fused(5053, &[&parts[0], &inner]);
    outer.params = None;
    outer.base.text = format!("{}\n{}", parts[0].base.text, inner.base.text);
    outer.radiant.text = format!("{}\n{}", parts[0].radiant.text, inner.radiant.text);
    assert_eq!(
        face_of_def(&outer, false, Locale::En, json!({ "inPlay": {} }))
            .text
            .full,
        each_filled(&parts, &[false; 3], &[None, None, None])
    );
}

// ---- A unit holding gear (issue #5050) ----

const RADI: &str = "stinkyscapeplus-060";
const REPEATER: &str = "stinkyscape-051";

fn equipped_radi() -> jackioh_engine::wire::CardDef {
    let once = fused_into(1, &[&catalog_def(REPEATER)], &catalog_def(RADI));
    fused_into(2, &[&catalog_def(BEAM)], &once)
}

/// R5050000: a unit holding gear prints as a Starship (R2249000): named for its host, text filled, then the
/// gear oldest first, each on its own face. A Weapon on a Unit is gear too.
#[test]
fn r5050000_a_unit_holding_gear_prints_its_host_and_lists_its_gear() {
    let radi = catalog_def(RADI);
    let def = equipped_radi();
    assert_eq!(def.name, "Radi", "PREMISE: the engine keeps its name");
    for radiant in [false, true] {
        let face = face_of_def(&def, radiant, Locale::En, json!({ "inPlay": {} }));
        assert_eq!(face.name, "Radi");
        let kind = if radiant {
            jackioh_engine::wire::FaceKind::Radiant
        } else {
            jackioh_engine::wire::FaceKind::Base
        };
        assert_eq!(
            face.text.full,
            jackioh_engine::wire::fill_params(&radi, kind, None)
        );
        let gear = face.equipped.expect("its gear listed");
        assert_eq!(gear.host, RADI);
        assert_eq!(
            gear.list
                .iter()
                .map(|piece| (piece.def_id.as_str(), piece.radiant))
                .collect::<Vec<_>>(),
            vec![(REPEATER, radiant), (BEAM, radiant)]
        );
        assert!(gear.gear, "headed Equipped");
        assert_eq!(gear.term.map(|term| term.id).as_deref(), Some("Equip"));
    }
    let one = fused_into(3, &[&catalog_def(BEAM)], &catalog_def("core-020"));
    let face = face_of_def(&one, false, Locale::En, json!({ "inPlay": {} }));
    assert_eq!(face.name, "Pointmaster");
    assert_eq!(face.text.full, "Rush, First Strike");
    assert_eq!(
        face.equipped.map(|gear| gear.list.len()),
        Some(1),
        "Beam mk3 equipped on Pointmaster"
    );
}

/// R5050000: the keywords the gear lends read as gained, the host's printed ones as printed.
#[test]
fn r5050000_what_the_gear_lends_reads_as_gained() {
    let one = fused_into(4, &[&catalog_def(BEAM)], &catalog_def("core-020"));
    let face = face_of_def(
        &one,
        false,
        Locale::En,
        json!({ "inPlay": {}, "live": { "attack": 1, "health": 1, "maxHealth": 1, "keywords": [
            { "kind": "Rush" }, { "kind": "First Strike" }, { "kind": "Pierce" }
        ] } }),
    );
    assert_eq!(
        face.gained.iter().map(keyword_key).collect::<Vec<_>>(),
        vec!["Pierce".to_string()]
    );
}

/// R5050000: only a unit holds gear: a Starship lists its pieces (R2249000), gear fused onto gear has no
/// host, and a host of two non-gear cards prints as the Fuse joined it.
#[test]
fn r5050000_a_starship_and_cards_fused_together_list_nothing() {
    let hull = catalog_def(HULL);
    let ship = fused_into(5, &[&catalog_def(BEAM)], &hull);
    let starship = face_of_def(
        &ship,
        false,
        Locale::En,
        json!({ "inPlay": { "starship": { "pieces": 1, "name": null } } }),
    );
    assert!(starship.equipped.is_none());
    assert_eq!(starship.name, "Dormant Starship");
    let gear_only = fused(6, &[&catalog_def(BEAM), &catalog_def(REPEATER)]);
    assert!(
        face_of_def(&gear_only, false, Locale::En, json!({ "inPlay": {} }))
            .equipped
            .is_none()
    );
}

/// R9157000: a card anything was fused into prints its own name and text, and lists what went in, oldest
/// first: a card fused in with cards already in it lists as all of them.
#[test]
fn r9157000_a_card_others_were_fused_into_prints_itself_and_lists_them_as_fused() {
    let citadel = catalog_def("stinkyscape-114");
    let once = fused_into(1, &[&catalog_def("core-011"), &catalog_def(BEAM)], &citadel);
    let guest = fused_into(2, &[&catalog_def(REPEATER)], &catalog_def("core-020"));
    let twice = fused_into(3, &[&guest], &once);
    let face = face_of_def(&twice, false, Locale::En, json!({ "inPlay": {} }));
    assert_eq!(face.name, "Arctic Citadel");
    assert_eq!(
        face.text.full,
        printed("stinkyscape-114", false, Locale::En).text.full
    );
    let held = face.equipped.expect("what was fused in");
    assert_eq!(held.host, "stinkyscape-114");
    assert_eq!(
        held.list
            .iter()
            .map(|piece| piece.def_id.as_str())
            .collect::<Vec<_>>(),
        ["core-011", BEAM, REPEATER, "core-020"]
    );
    assert!(!held.gear, "a list with a card that is no gear is headed Fused");
    assert_eq!(held.term.map(|term| term.id).as_deref(), Some("Fuse"));
}

/// R9455000: a Resource and Spice with a card fused in print the Credits they pay; fused in, neither lends them.
#[test]
fn r9455000_a_fused_resource_and_spice_print_their_credits() {
    let menace = catalog_def("core-019");
    for (n, id) in [(1, "stinkyscape-t-gellium"), (2, "stinkyscape-089")] {
        let plain = catalog_def(id);
        for radiant in [false, true] {
            let line = |def: &jackioh_engine::wire::CardDef| {
                face_of_def(def, radiant, Locale::En, json!({}))
                    .credits_line
                    .clone()
            };
            assert!(!line(&plain).is_empty(), "PREMISE: {id} prints its Credits");
            assert_eq!(
                line(&fused_into(n, &[&menace], &plain)),
                line(&plain),
                "{id}, radiant {radiant}"
            );
            assert_eq!(
                line(&fused_into(n + 2, &[&plain], &menace)),
                "",
                "{id}, radiant {radiant}"
            );
        }
    }
}

/// R5482006: Jilliax Deluxe with two Modules prints as a unit holding gear: its own name, the Modules under
/// Equipped, on either face, as its catalog entry refers to them.
#[test]
fn r5482006_jilliax_deluxe_lists_its_modules_as_equipped() {
    const JILLIAX: &str = "felinorsvshumans-112";
    const DURABILITY: &str = "felinorsvshumans-112-2";
    const PERFECT: &str = "felinorsvshumans-112-11";
    let jilliax = catalog_def(JILLIAX);
    let mut refs: Vec<String> = jilliax.refs.clone().unwrap_or_default();
    refs.sort();
    let mut modules: Vec<String> = jackioh_shared::face::fused::JILLIAX_MODULE_IDS
        .iter()
        .map(|id| (*id).to_string())
        .collect();
    modules.sort();
    assert_eq!(
        modules, refs,
        "the Modules are the cards Jilliax Deluxe refers to"
    );
    let def = fused_into(9, &[&catalog_def(DURABILITY), &catalog_def(PERFECT)], &jilliax);
    for radiant in [false, true] {
        let face = face_of_def(&def, radiant, Locale::En, json!({ "inPlay": {} }));
        assert_eq!(face.name, "Jilliax Deluxe", "radiant {radiant}");
        let gear = face.equipped.expect("its Modules listed");
        assert_eq!(gear.host, JILLIAX);
        let mut listed: Vec<&str> = gear.list.iter().map(|piece| piece.def_id.as_str()).collect();
        listed.sort_unstable();
        assert_eq!(listed, vec![PERFECT, DURABILITY], "radiant {radiant}");
        assert!(gear.term.is_some(), "the Equip term heads the list");
    }
}

/// R5050000, R1301: a Chinese face names a unit holding gear for its host in Chinese, and prints its host's text.
#[test]
fn r5050000_a_chinese_face_names_the_host_in_chinese() {
    let def = equipped_radi();
    let radi_zh = printed(RADI, false, Locale::ZhCn);
    assert_ne!(radi_zh.name, "Radi", "PREMISE: Radi has a Chinese name");
    let face = face_of_def(&def, false, Locale::En, json!({ "chinese": true, "inPlay": {} }));
    assert_eq!(face.name, radi_zh.name);
    assert_eq!(face.english_name.as_deref(), Some("Radi"));
    assert_eq!(face.text.full, radi_zh.text.full);
}

/// R5722000: the terms whose label says what they do, which print bold with no tooltip.
const NO_TIP: [&str; 18] = [
    "Can't attack",
    "Only Units in this lane can attack this",
    "Untributable",
    "Choose one",
    "Once per turn",
    "Steal",
    "Set health",
    "Evolves when",
    "Awaken",
    "Unlock",
    "Trigger a Cry",
    "Can't Defend",
    "Start of turn",
    "End of turn",
    "Buff",
    "Nerf",
    "Transform",
    "When launched",
];

#[test]
fn r5722000_a_self_explanatory_term_is_bold_but_has_no_glossary_line() {
    use jackioh_shared::face::glossary::{entry, glossary_for, row_of, terms_in};
    for id in NO_TIP {
        let row = row_of(id).unwrap_or_else(|| panic!("{id} is a glossary row"));
        assert!(!row.tip, "{id} has no tooltip");
        let text: Vec<char> = row.label.chars().collect();
        assert_eq!(terms_in(&text), vec![id], "{id} is still matched, so bold");
        for tongue in [Tongue::English, Tongue::Chinese] {
            assert!(
                glossary_for(&text, &[], &[], tongue).is_empty(),
                "{id} has no line"
            );
        }
        assert!(!entry(id).expect("an entry").tip, "{id}");
    }
    for kind in [
        KeywordKind::CantAttack,
        KeywordKind::Untributable,
        KeywordKind::CantDefend,
    ] {
        assert!(
            glossary_for(&[], &[kind], &[], Tongue::English).is_empty(),
            "{kind:?}"
        );
    }
    assert!(glossary_for(&[], &[], &["Buff".into(), "Nerf".into()], Tongue::Chinese).is_empty());
}

#[test]
fn r5722000_every_other_term_keeps_its_line_in_both_languages() {
    use jackioh_shared::face::glossary::{glossary_for, row_of};
    let keep = [
        "Immune to Spells",
        "When this awakens",
        "Taunt",
        "Death",
        "Exile",
        "Counter",
        "Frozen",
        "Freeze",
        "Indestructible",
        "Aura",
        "Lifesteal",
        "Windfury",
        "Discover",
        "Bounce",
        "Dormant",
        "Lock",
        "Cry",
    ];
    for id in keep {
        let row = row_of(id).unwrap_or_else(|| panic!("{id} is a glossary row"));
        let text: Vec<char> = row.label.chars().collect();
        for tongue in [Tongue::English, Tongue::Chinese] {
            let entries = glossary_for(&text, &[], &[], tongue);
            assert_eq!(entries.len(), 1, "{id}");
            assert_eq!(entries[0].id, id);
            assert!(entries[0].tip, "{id}");
        }
    }
}

#[test]
fn r5722000_a_card_prints_the_flagged_keyword_bold_and_lists_the_rest() {
    let face = printed("core-003", false, Locale::En);
    let keywords: Vec<(&str, bool)> = flatten(&face.text.spans)
        .into_iter()
        .filter_map(|span| match span {
            Span::Keyword { entry, .. } => Some((entry.id.as_str(), entry.tip)),
            _ => None,
        })
        .collect();
    assert_eq!(
        keywords,
        vec![
            ("Can't attack", false),
            ("Can't Defend", false),
            ("Taunt", true),
            ("Divine Shield", true),
            ("Reborn", true)
        ]
    );
    for locale in [Locale::En, Locale::ZhCn] {
        let ids: Vec<String> = printed("core-003", false, locale)
            .glossary
            .into_iter()
            .map(|e| e.id)
            .collect();
        assert_eq!(ids, ["Taunt", "Divine Shield", "Reborn"], "{locale:?}");
    }
}

#[test]
fn r5722000_an_entry_without_tip_on_the_wire_has_one() {
    let entry: jackioh_shared::face::types::GlossaryEntry =
        serde_json::from_value(json!({ "id": "Taunt", "label": "Taunt", "rule": "r", "section": "§6.1" }))
            .expect("an entry");
    assert!(entry.tip);
}

/// R5049000, R1301: a Chinese face fills each part's Chinese template with its own numbers (#5556): a
/// Smoothie of Fluffruit and a Radiant Juicy Kumquat Melon prints "+1/+1" and "减少(2)点", never `{stats}` or
/// `{discount}`, as gained text and on the fusion's face.
#[test]
fn r5049000_a_chinese_face_fills_each_parts_chinese_template() {
    let parts = ["felinorsvshumans-066", "meditative-004"].map(catalog_def);
    let forced = [false, true];
    let def = fused_text(5556, &parts, &forced);
    let want = ["+1/+1", "减少(2)点"];
    let check = |face: FaceModel| {
        assert!(!face.text.full.contains('{'), "{}", face.text.full);
        for wanted in want {
            assert!(face.text.full.contains(wanted), "{wanted} in {}", face.text.full);
        }
    };
    check(face_of_def(&def, false, Locale::ZhCn, json!({ "inPlay": {} })));
    let first = json!({ "stats": 1, "discount": 2 });
    for params in [json!(null), first] {
        for locale in [Locale::ZhCn, Locale::En] {
            let smoothie = in_play(
                "stinkyscapeplus-017",
                false,
                locale,
                json!({
                    "chinese": true,
                    "inPlay": { "copies": { "def": def, "radiant": false, "params": params } },
                }),
            );
            check(smoothie);
        }
    }
}

// ---- R5693000: long descriptions (issue #5693) ------------------------------------------------------------

/// `key`'s printed number on a face of `def`.
fn param_of(def: &jackioh_engine::wire::CardDef, key: &str, radiant: bool) -> i32 {
    let param = def
        .params
        .iter()
        .flatten()
        .find(|param| param.key == key)
        .unwrap_or_else(|| panic!("{} declares no {key}", def.id));
    if radiant { param.radiant } else { param.base }
}

fn long_words_of(face: &FaceModel) -> String {
    words(&face.long.as_ref().expect("a long description").spans)
}

#[test]
fn r5693000_efficiency_dividend_spells_out_its_rules_on_both_faces() {
    let def = catalog_def("core-024");
    let base = long_words_of(&printed("core-024", false, Locale::En));
    let damage = param_of(&def, "damage", false);
    let heal = param_of(&def, "heal", false);
    assert!(
        base.contains(&format!("deal {damage}X damage to a Unit")),
        "{base}"
    );
    assert!(
        base.contains(&format!("heal any Unit or hero by {heal}X")),
        "{base}"
    );
    assert!(base.contains("X is the mana you pay for this"), "{base}");
    assert!(
        base.contains("returns from your graveyard to your hand"),
        "{base}"
    );

    let radiant_face = printed("core-024", true, Locale::En);
    let radiant = long_words_of(&radiant_face);
    let damage = param_of(&def, "damage", true);
    let heal = param_of(&def, "heal", true);
    assert!(
        radiant.contains(&format!("deal {damage}X damage to a Unit")),
        "{radiant}"
    );
    assert!(
        radiant.contains(&format!("heal any Unit or hero by {heal}X")),
        "{radiant}"
    );
    assert!(radiant.contains("X+1 extra mana"), "{radiant}");
    let spans = &radiant_face.long.as_ref().expect("a long description").spans;
    assert!(
        !marked(spans).is_empty(),
        "the Radiant face marks what its base face's lacks"
    );
}

#[test]
fn r5693000_a_tuned_number_moves_the_long_description() {
    let mut def = catalog_def("core-024");
    for param in def.params.iter_mut().flatten() {
        if param.key == "heal" {
            param.base = 5;
            param.radiant = 9;
        }
    }
    let base = long_words_of(&face_of_def(&def, false, Locale::En, json!({})));
    let radiant = long_words_of(&face_of_def(&def, true, Locale::En, json!({})));
    assert!(base.contains("by 5X"), "{base}");
    assert!(radiant.contains("by 9X"), "{radiant}");
    let catalog_heal = param_of(&catalog_def("core-024"), "heal", false);
    assert!(!base.contains(&format!("by {catalog_heal}X")), "{base}");
}

/// R8855000: the count stays beside the summon, ahead of the stop condition the text states (R5686000).
#[test]
fn r8855000_wax_ragers_count_sits_beside_its_summon() {
    let cases = [
        (false, Locale::En, "Death: Summon a Wax Rager {1/1}, unless "),
        (
            true,
            Locale::En,
            "Death: Summon a Radiant Wax Rager {1/1}, unless ",
        ),
        (false, Locale::ZhCn, "亡语：召唤一个狂怒蜡人 {1/1}，除非"),
        (true, Locale::ZhCn, "亡语：召唤一个光辉狂怒蜡人 {1/1}，除非"),
    ];
    for (radiant, locale, start) in cases {
        let label = if radiant {
            "Summon a Radiant Wax Rager"
        } else {
            "Summon a Wax Rager"
        };
        let face = in_play(
            "stinkyscapeplusplus-010",
            radiant,
            locale,
            json!({ "inPlay": { "preview": [{ "label": label, "value": 1, "display": "1/1" }] } }),
        );
        let text = words(&face.text.spans);
        assert!(text.starts_with(start), "{text}");
    }
}

/// R7167002, R3800004: both Disruptors' long descriptions say when a Unit is not attacked.
#[test]
fn r5693000_the_warp_disruptors_say_when_they_stop() {
    for id in ["stinkyscape-023", "stinkyscape-024"] {
        for radiant in [false, true] {
            let long = long_words_of(&printed(id, radiant, Locale::En));
            assert!(
                long.contains("This answers each Unit at most once a turn"),
                "{id}: {long}"
            );
            assert!(
                long.contains(
                    "no Unit that arrives later in the same action and turn is attacked by either card"
                ),
                "{id}: {long}"
            );
        }
    }
}

#[test]
fn r5693000_stinky_call_to_chaos_states_its_caps() {
    use jackioh_engine::config::{
        CALL_TO_CHAOS_CHAIN_CAP, CHAOS_STINKY_DEATH_WATCH_CAP, CHAOS_STINKY_DEATH_WATCH_CASTS_PER_TURN,
    };
    for radiant in [false, true] {
        let long = long_words_of(&printed("stinkyscape-150", radiant, Locale::En));
        for cap in [
            format!("at most {CHAOS_STINKY_DEATH_WATCH_CAP} of these watches"),
            format!("at most {CHAOS_STINKY_DEATH_WATCH_CASTS_PER_TURN} Calls to Chaos for you in a turn"),
            format!("one chain of them casts at most {CALL_TO_CHAOS_CHAIN_CAP}."),
        ] {
            assert!(long.contains(&cap), "{cap}: {long}");
        }
    }
}

#[test]
fn r5693000_none_without_words_in_play_for_an_older_text_or_in_chinese() {
    assert_eq!(
        printed("core-020", false, Locale::En).long,
        None,
        "a card without words"
    );
    assert_eq!(
        in_play("core-024", false, Locale::En, json!({})).long,
        None,
        "a face in play"
    );
    let mut older = catalog_def("core-024");
    older.base.text.push_str(" Older.");
    assert_eq!(
        face_of_def(&older, false, Locale::En, json!({})).long,
        None,
        "an older text"
    );
    assert_eq!(
        printed("core-024", false, Locale::ZhCn).long,
        None,
        "no Chinese words"
    );
}

#[test]
fn r5693000_every_long_description_is_a_catalog_cards_with_its_numbers() {
    use jackioh_shared::face::data::LONG_TEXTS;
    use jackioh_shared::face::long::long_text_problems;
    ready();
    assert!(!LONG_TEXTS.is_empty());
    assert_eq!(
        long_text_problems(LONG_TEXTS, registered_catalog()),
        Vec::<String>::new()
    );
}

#[test]
fn r5693000_the_check_names_an_unknown_card_and_a_wrong_or_missing_number() {
    use jackioh_shared::face::data::{LongPair, LongWords};
    use jackioh_shared::face::long::long_text_problems;
    ready();
    let words = |en: &'static str| LongWords { en, zh: None };
    let right = "deal {damage}X damage; heal by {heal}X.";
    let problems = |id: &'static str, pair: LongPair| long_text_problems(&[(id, pair)], registered_catalog());
    let one = |id, pair| {
        let found = problems(id, pair);
        assert_eq!(found.len(), 1, "{found:?}");
        found[0].clone()
    };
    assert!(one("core-999", (words(right), None)).contains("no card"));
    assert!(
        one(
            "core-024",
            (words("{nope} {damage}X {heal}X"), Some(words(right)))
        )
        .contains("{nope}")
    );
    assert!(one("core-024", (words("deal {damage}X damage."), Some(words(right)))).contains("leaves out"));
    assert!(one("core-024", (words(right), None)).contains("Radiant words"));
    assert_eq!(
        problems("core-024", (words(right), Some(words(right)))),
        Vec::<String>::new()
    );
}

#[test]
fn r5693000_no_card_or_face_is_written_twice() {
    use jackioh_shared::face::long::{LONG_TEXTS_JSON, repeated_keys};
    assert_eq!(repeated_keys(LONG_TEXTS_JSON), Some(Vec::new()));
    let twice = r#"{ "texts": { "core-024": { "base": { "en": "a" } }, "core-024": { "base": { "en": "b", "en": "c" } } } }"#;
    assert_eq!(
        repeated_keys(twice),
        Some(vec![
            "texts.core-024".to_string(),
            "texts.core-024.base.en".to_string()
        ])
    );
    assert_eq!(repeated_keys("{ not json"), None);
}

#[test]
fn r5693000_the_file_keeps_the_catalogs_order_set_by_set() {
    use jackioh_shared::face::long::{LONG_TEXTS_JSON, long_text_order_problems, written_ids};
    ready();
    let catalog = registered_catalog();
    let ids = written_ids(LONG_TEXTS_JSON).expect("long-texts.json has its texts");
    assert_eq!(long_text_order_problems(&ids, catalog), Vec::<String>::new());
    let owned = |ids: &[&str]| ids.iter().map(|id| (*id).to_string()).collect::<Vec<_>>();
    let found = long_text_order_problems(&owned(&["core-024", "classic-006", "core-031"]), catalog);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("core-031: a card of Core filed after classic-006"),
        "{found:?}"
    );
    assert_eq!(
        long_text_order_problems(
            &owned(&["core-024", "core-999", "core-031", "classic-006"]),
            catalog
        ),
        Vec::<String>::new()
    );
    assert_eq!(written_ids("{ \"texts\": [] }"), None);
}

/// R5865551: Heroic (§6.3, its Mighty play's label included) and Cast on Discard (§6.2) are terms with their
/// lines in both languages, and "Heroic" never bolds or explains inside the name of #98 Heroic Power.
#[test]
fn r5865551_heroic_and_cast_on_discard_are_terms_and_heroic_power_stays_plain() {
    use jackioh_shared::face::glossary::{glossary_for, row_of, terms_in};
    let chars = |text: &str| -> Vec<char> { text.chars().collect() };
    assert_eq!(row_of("Heroic").map(|row| row.section), Some("§6.3"));
    assert_eq!(row_of("Cast on Discard").map(|row| row.section), Some("§6.2"));
    assert_eq!(terms_in(&chars("Heroic\nMighty (+2): Draw 2.")), vec!["Heroic"]);
    assert_eq!(
        terms_in(&chars("Cast on Discard: Draw 4.")),
        vec!["Cast on Discard"]
    );
    assert_eq!(terms_in(&chars("Cast on Discard")), vec!["Cast on Discard"]);
    // The name of #98 is no term, alone or beside the term.
    assert!(terms_in(&chars("Heroic Power")).is_empty());
    assert!(
        glossary_for(
            &chars("Shuffle a Heroic Power into your deck."),
            &[],
            &[],
            Tongue::English
        )
        .is_empty()
    );
    assert_eq!(
        terms_in(&chars(
            "Add a random Heroic card and a Heroic Power to your hand."
        )),
        vec!["Heroic"]
    );
    for (id, chinese) in [("Heroic", "英勇"), ("Cast on Discard", "弃牌时施放")] {
        let english = glossary_for(&chars(id), &[], &[], Tongue::English);
        assert_eq!(
            english.iter().map(|entry| entry.id.as_str()).collect::<Vec<_>>(),
            vec![id]
        );
        let lines = glossary_for(&chars(id), &[], &[], Tongue::Chinese);
        assert_eq!(lines.len(), 1, "{id}");
        assert_eq!(lines[0].label, chinese);
        assert!(!lines[0].rule.is_empty(), "{id}");
    }
}

const HEROIC_CARDS: [(&str, [&str; 4]); 7] = [
    (
        "vainglorious-038",
        ["reizan", "shingetsu", "tsukuyomi", "unguarded"],
    ),
    (
        "vainglorious-044",
        [
            "captainOfTheGuard",
            "mercilessPursuit",
            "stormguard",
            "blastTremor",
        ],
    ),
    (
        "vainglorious-054",
        ["melodiousTune", "harmony", "discord", "powerBallad"],
    ),
    (
        "vainglorious-069",
        ["devastationFlail", "wolfsMaw", "overwhelm", "ironMandate"],
    ),
    (
        "vainglorious-096-1",
        ["verdantAria", "starlightSonata", "ironRequiem", "staticLullaby"],
    ),
    (
        "vainglorious-106",
        [
            "arcanePassage",
            "principalArcanum",
            "imperialSigil",
            "brightBulwark",
        ],
    ),
    (
        "vainglorious-177",
        ["lightRibbons", "shadowTendrils", "royalAmnesty", "wickedEscapade"],
    ),
];

fn heroic_options_of(face: &FaceModel) -> &[jackioh_shared::face::types::HeroicOption] {
    face.heroic_options.as_deref().unwrap_or_default()
}

fn option_lines_of(face: &FaceModel) -> Vec<String> {
    face.text
        .full
        .lines()
        .filter(|line| {
            heroic_options_of(face).iter().any(|option| {
                line.starts_with(&format!("{}: ", option.name))
                    || line.starts_with(&format!("{}：", option.name))
            })
        })
        .map(str::to_string)
        .collect()
}

#[test]
fn r8395000_a_heroic_face_prints_its_names_and_not_its_options_lines() {
    for (id, keys) in HEROIC_CARDS {
        for radiant in [false, true] {
            for locale in [Locale::En, Locale::ZhCn] {
                let at = format!(
                    "{id} {} {}",
                    if radiant { "radiant" } else { "base" },
                    locale_name(locale)
                );
                let face = printed(id, radiant, locale);
                let label = if locale == Locale::En {
                    "Heroic: "
                } else {
                    "英勇："
                };
                assert!(
                    face.text.full.contains(label),
                    "{at}: the Heroic line stays: {}",
                    face.text.full
                );
                assert_eq!(heroic_options_of(&face).len(), 4, "{at}");
                assert_eq!(
                    heroic_options_of(&face)
                        .iter()
                        .map(|option| option.key.as_str())
                        .collect::<Vec<_>>(),
                    keys,
                    "{at}: the keys are the plays' modes"
                );
                for option in heroic_options_of(&face) {
                    assert!(
                        !option.name.is_empty() && !option.words.is_empty(),
                        "{at}: {option:?}"
                    );
                    assert!(
                        face.text.full.contains(&option.name),
                        "{at}: the Heroic line names {}",
                        option.name
                    );
                    assert!(
                        !option.words.contains('{'),
                        "{at}: numbers are filled: {}",
                        option.words
                    );
                    assert!(
                        !face.text.full.contains(&option.words),
                        "{at}: {} printed",
                        option.name
                    );
                }
                assert_eq!(option_lines_of(&face), Vec::<String>::new(), "{at}");
                let reminders: Vec<&str> = face
                    .glossary
                    .iter()
                    .filter(|entry| entry.id.starts_with("Heroic option "))
                    .map(|entry| entry.label.as_str())
                    .collect();
                assert_eq!(
                    reminders,
                    heroic_options_of(&face)
                        .iter()
                        .map(|option| option.name.as_str())
                        .collect::<Vec<_>>(),
                    "{at}"
                );
                if locale == Locale::ZhCn {
                    let english = printed(id, radiant, Locale::En);
                    assert_ne!(
                        heroic_options_of(&face)[0].name,
                        heroic_options_of(&english)[0].name,
                        "{at}"
                    );
                }
            }
        }
    }
}

#[test]
fn r8395000_a_heroic_face_keeps_its_other_lines() {
    let face = printed("vainglorious-044", false, Locale::En);
    assert_eq!(
        face.text.full,
        "Heroic: Captain of the Guard, Merciless Pursuit, Stormguard or Blast Tremor.\nMighty: Tribute 5.\nWhen this attacks, Freeze and Vanilla its target."
    );
    assert_eq!(heroic_options_of(&face)[0].name, "Captain of the Guard");
    assert_eq!(
        heroic_options_of(&face)[0].words,
        "Gain +1 Armor for each time this game you've Frozen or Vanilla'd an enemy."
    );
    let viola = printed("vainglorious-054", true, Locale::En);
    assert!(
        viola
            .text
            .full
            .contains("\nCry: Add a Harmony Note, a Discord Note"),
        "{}",
        viola.text.full
    );
    assert!(
        viola.text.full.contains("\nMighty: Discard your deck.\n"),
        "{}",
        viola.text.full
    );
    let plain = printed("core-001", false, Locale::En);
    assert!(heroic_options_of(&plain).is_empty());
}

#[test]
fn r8395000_a_field_heroic_card_prints_its_kept_options_lines() {
    let field = |locale: Locale, heroic: Value| {
        in_play(
            "vainglorious-054",
            false,
            locale,
            json!({ "inPlay": { "heroic": heroic } }),
        )
    };
    let harmony = field(Locale::En, json!({ "options": ["harmony"] }));
    assert!(
        harmony
            .text
            .full
            .contains("\nHarmony: Gain \"Activate: Cast a Harmony Note.\""),
        "{}",
        harmony.text.full
    );
    for dropped in ["Melodious Tune: ", "Discord: ", "Power Ballad: "] {
        assert!(!harmony.text.full.contains(&format!("\n{dropped}")), "{dropped}");
    }
    assert!(
        heroic_options_of(&harmony).is_empty(),
        "a field card prints its options, it lists none"
    );
    assert!(
        harmony
            .text
            .full
            .starts_with("Heroic: Melodious Tune, Harmony, Discord or Power Ballad.")
    );
    let mighty = field(
        Locale::En,
        json!({ "options": ["melodiousTune", "harmony", "discord", "powerBallad"], "mighty": true }),
    );
    for name in ["Melodious Tune", "Harmony", "Discord", "Power Ballad"] {
        assert!(
            mighty.text.full.contains(&format!("\n{name}: ")),
            "{name}: {}",
            mighty.text.full
        );
    }
    let zh = field(Locale::ZhCn, json!({ "options": ["harmony"] }));
    assert!(
        zh.text.full.contains("\n和谐：获得“激活：施放一个和谐音符。”"),
        "{}",
        zh.text.full
    );
    assert!(!zh.text.full.contains("\n不和："));
    let none = field(Locale::En, json!({}));
    assert_eq!(option_lines_of(&none), Vec::<String>::new());
    let radiant = in_play(
        "vainglorious-054",
        true,
        Locale::En,
        json!({ "inPlay": { "heroic": { "options": ["harmony"] } } }),
    );
    assert!(radiant.text.full.contains("\nHarmony: "), "{}", radiant.text.full);
    assert!(radiant.short.is_none() || radiant.clamp, "{:?}", radiant.short);
}

#[test]
fn r8395000_a_heroic_face_in_hand_keeps_the_reminders_of_its_options_words() {
    for (id, keys) in HEROIC_CARDS {
        for radiant in [false, true] {
            for locale in [Locale::En, Locale::ZhCn] {
                let at = format!(
                    "{id} {} {}",
                    if radiant { "radiant" } else { "base" },
                    locale_name(locale)
                );
                let hand = printed(id, radiant, locale);
                let all = in_play(
                    id,
                    radiant,
                    locale,
                    json!({ "inPlay": { "heroic": { "options": keys, "mighty": true } } }),
                );
                let held: Vec<&str> = hand.glossary.iter().map(|entry| entry.id.as_str()).collect();
                for entry in all.glossary.iter() {
                    assert!(
                        held.contains(&entry.id.as_str()),
                        "{at}: {} lost: {held:?}",
                        entry.id
                    );
                }
            }
        }
    }
    let hand: Vec<String> = printed("vainglorious-044", false, Locale::En)
        .glossary
        .into_iter()
        .map(|entry| entry.id)
        .collect();
    for term in ["Armor", "Rush", "Windfury"] {
        assert!(hand.iter().any(|id| id == term), "{term}: {hand:?}");
    }
}

#[test]
fn r8395000_a_face_without_a_heroic_line_is_as_it_was() {
    let plain = in_play("core-001", false, Locale::En, json!({}));
    let with = in_play(
        "core-001",
        false,
        Locale::En,
        json!({ "inPlay": { "heroic": { "options": ["x"] } } }),
    );
    assert_eq!(plain.text, with.text);
    assert!(heroic_options_of(&with).is_empty());
}

/// R7599000: a seen card in the opponent's hand is listed face up; its unseen neighbor is not.
#[test]
fn r7599000_a_seen_card_in_the_opponents_hand_has_its_live_face() {
    use jackioh_engine::testkit::scenario;

    jackioh_cards::register_all();
    let mut built = scenario(json!({
        "seed": "r7599000-face",
        "active": "p1",
        "p1": { "library": ["core-005", "core-005"] },
        "p2": { "hand": ["core-005", "core-008"], "library": ["core-005", "core-005"] },
    }));
    let hand: Vec<String> = built
        .hand(PlayerId::P2)
        .iter()
        .map(|card| card.id.clone())
        .collect();
    built.state_mut().players[PlayerId::P2].revealed_hand_cards = Some(vec![hand[1].clone()]);
    let view = jackioh_engine::view_for(built.state(), PlayerId::P1);
    let faces = view_faces(view.clone());
    let face = faces.get(&hand[1]).expect("a face for the seen card");
    assert_eq!(face.def_id, "core-008");
    assert!(face.in_play);
    assert!(!faces.contains_key(&hand[0]), "the unseen card has no face");
    assert_eq!(
        named_face(&view, named("core-008", false, Some(&hand[1]), None)).def_id,
        "core-008"
    );
}

// ---- R5865303: the numbers a card was made with, on its face ----

const JOLT: &str = "vainglorious-062-1";
const JOLT_PRINTED_EN: &str =
    "Costs its Unit's Cost. Deal damage equal to its Unit's Attack and heal your hero by its Unit's Health.";
const JOLT_PRINTED_ZH: &str =
    "法力值消耗与其单位相同。造成等同于其单位攻击力的伤害，并为你的英雄恢复等同于其单位生命值的生命值。";
const STAMPED_COST: i32 = 3;
const STAMPED_DAMAGE: i32 = 9;
const STAMPED_HEAL: i32 = 9;
/// What a Radiant Jolt deals and heals for those: the script's `RADIANT_TIMES` (its own test pins it) times.
const RADIANT_DAMAGE: i32 = 18;

fn stamp() -> Value {
    json!({ "cost": STAMPED_COST, "damage": STAMPED_DAMAGE, "heal": STAMPED_HEAL })
}

fn jolt_in(radiant: bool, stamped: Option<Value>) -> jackioh_engine::wire::CardView {
    let mut card = json!({
        "instanceId": "jolt1",
        "defId": JOLT,
        "radiant": radiant,
        "cost": STAMPED_COST,
        "fixedX": STAMPED_COST,
    });
    if let Some(stamped) = stamped {
        card["stamped"] = stamped;
    }
    pile_card(card)
}

fn jolt_text(radiant: bool, stamped: Option<Value>, locale: Locale) -> (String, Vec<String>) {
    ready();
    let mut view = a_view();
    view.you.graveyard.push(jolt_in(radiant, stamped));
    let FaceAnswer::Faces { faces } = apply(&FaceCall::View {
        view: Box::new(view),
        locale,
    }) else {
        panic!("faces")
    };
    let face = &faces["jolt1"];
    (words(&face.text.spans), marked(&face.text.spans))
}

#[test]
fn r5865303_a_stamped_second_jolt_words_its_damage_and_heal() {
    let (en, _) = jolt_text(false, Some(stamp()), Locale::En);
    assert_eq!(en, "Costs (3). Deal 9 damage and heal your hero by 9.");
    let (zh, _) = jolt_text(false, Some(stamp()), Locale::ZhCn);
    assert_eq!(zh, "法力值消耗为(3)。造成9点伤害，并为你的英雄恢复9点生命值。");
    let (en, marks) = jolt_text(true, Some(stamp()), Locale::En);
    assert_eq!(en, "Costs (3). Deal 18 damage and heal your hero by 18.");
    assert_eq!(
        marks,
        [RADIANT_DAMAGE.to_string(), RADIANT_DAMAGE.to_string()],
        "the doubled numbers are marked"
    );
    let (zh, marks) = jolt_text(true, Some(stamp()), Locale::ZhCn);
    assert_eq!(zh, "法力值消耗为(3)。造成18点伤害，并为你的英雄恢复18点生命值。");
    assert_eq!(marks.len(), 2);
}

/// A name the stamp lacks is 0, as the script reads it; a stamp with no cost keeps the cost line.
#[test]
fn r5865303_a_stamp_missing_a_number_words_it_as_the_script_reads_it() {
    let (en, _) = jolt_text(false, Some(json!({ "damage": STAMPED_DAMAGE })), Locale::En);
    assert_eq!(
        en,
        "Costs its Unit's Cost. Deal 9 damage and heal your hero by 0."
    );
    let (zh, _) = jolt_text(false, Some(json!({ "damage": STAMPED_DAMAGE })), Locale::ZhCn);
    assert_eq!(
        zh,
        "法力值消耗与其单位相同。造成9点伤害，并为你的英雄恢复0点生命值。"
    );
}

#[test]
fn r5865303_an_unstamped_second_jolt_keeps_its_printed_words() {
    for stamped in [None, Some(json!({})), Some(json!({ "other": 4 }))] {
        for radiant in [false, true] {
            let (en, _) = jolt_text(radiant, stamped.clone(), Locale::En);
            let (zh, _) = jolt_text(radiant, stamped.clone(), Locale::ZhCn);
            let printed_en = printed(JOLT, radiant, Locale::En).text.full;
            let printed_zh = printed(JOLT, radiant, Locale::ZhCn).text.full;
            assert_eq!(
                (en.as_str(), zh.as_str()),
                (printed_en.as_str(), printed_zh.as_str())
            );
            if !radiant {
                assert_eq!((en.as_str(), zh.as_str()), (JOLT_PRINTED_EN, JOLT_PRINTED_ZH));
            }
        }
    }
}

/// The cast card (the log's and the one shown on its cast) is named by its instance, and reads the pile it
/// stands in: in `resolving` both seats read it.
#[test]
fn r5865303_a_cast_second_jolt_named_by_its_instance_shows_its_numbers() {
    ready();
    let mut view = a_view();
    view.opponent.resolving.push(jolt_in(false, Some(stamp())));
    let listed = named_face(&view, named(JOLT, false, Some("jolt1"), None));
    assert_eq!(
        words(&listed.text.spans),
        "Costs (3). Deal 9 damage and heal your hero by 9."
    );
    let unlisted = named_face(&view, named(JOLT, false, None, None));
    assert_eq!(
        unlisted.text.full, JOLT_PRINTED_EN,
        "a card named with no instance keeps its printed words"
    );
}

/// R243, rule 7: the rival's view of a Jolt in its owner's hand is a count, with no face and no numbers.
#[test]
fn r5865303_the_rival_sees_no_numbers_on_a_jolt_in_a_hand() {
    use jackioh_engine::testkit::scenario;

    ready();
    let mut built = scenario(json!({
        "seed": "r5865303-face",
        "active": "p1",
        "p1": { "hand": [JOLT], "library": ["core-005", "core-005"] },
        "p2": { "library": ["core-005", "core-005"] },
    }));
    let numbers: indexmap::IndexMap<String, i32> = serde_json::from_value(stamp()).expect("a stamp");
    built.state_mut().players[PlayerId::P1].hand[0].stamped = Some(numbers);
    let state = built.state().clone();
    let mine = jackioh_engine::view_for(&state, PlayerId::P1);
    let rival = jackioh_engine::view_for(&state, PlayerId::P2);
    let jackioh_engine::wire::HandView::Cards(hand) = &mine.you.hand else {
        panic!("the owner reads it")
    };
    let id = hand[0].instance_id.clone();
    let owner = view_faces(mine);
    assert_eq!(
        words(&owner[&id].text.spans),
        "Costs (3). Deal 9 damage and heal your hero by 9."
    );
    assert!(matches!(
        rival.opponent.hand,
        jackioh_engine::wire::HandView::Count { .. }
    ));
    let faces = view_faces(rival.clone());
    assert!(!faces.contains_key(&id), "no face for a hidden card");
    let sent = serde_json::to_string(&rival).expect("a view");
    assert!(!sent.contains("stamped"), "the rival's view holds no stamp");
    assert!(!sent.contains(&id), "nor the card");
}

/// The face's doubling (`SECOND_JOLT_RADIANT_TIMES`) is the script's: a Radiant Jolt stamped 9 and 9, cast,
/// deals and heals what its face words.
#[test]
fn r5865303_a_radiant_second_jolt_deals_and_heals_what_its_face_words() {
    use jackioh_engine::testkit::{pick, scenario};

    ready();
    const WOUND: i32 = 25;
    const HERO: i32 = 30;
    let mut built = scenario(json!({
        "seed": "r5865904-face",
        "active": "p1",
        "p1": { "hand": [{ "def": JOLT, "radiant": true }], "library": ["core-005", "core-005"], "mana": 10 },
        "p2": { "library": ["core-005", "core-005"] },
    }));
    let numbers: indexmap::IndexMap<String, i32> = serde_json::from_value(stamp()).expect("a stamp");
    built.state_mut().players[PlayerId::P1].hand[0].stamped = Some(numbers);
    built.state_mut().players[PlayerId::P1].hand[0].fixed_x = Some(STAMPED_COST);
    built.state_mut().players[PlayerId::P1].hero.health = HERO - WOUND;
    let jolt = built.hand(PlayerId::P1).remove(0);
    built.play(&jolt, json!({ "targets": pick::hero(PlayerId::P2) }));
    built.expect_health(PlayerId::P2, HERO - RADIANT_DAMAGE);
    built.expect_health(PlayerId::P1, HERO - WOUND + RADIANT_DAMAGE);
}

/// R8393000, R5865303: a Jolt in hand while Alternating Current (Spell Damage +1, Radiant +2) is face up reads
/// the damage its cast deals, and marks that number, and only that one, as moved by Spell Damage.
#[test]
fn r8393000_a_stamped_second_jolt_in_hand_reads_its_damage_raised_by_spell_damage() {
    use jackioh_engine::testkit::{pick, scenario};

    const CURRENT: &str = "vainglorious-062";
    const FRIEND: &str = "core-008";
    const HERO: i32 = 30;
    ready();
    for (current_radiant, jolt_radiant, raise, face_damage) in
        [(false, false, 1, 10), (true, true, 2, 20), (false, true, 1, 19)]
    {
        let mut built = scenario(json!({
            "seed": "r8393000-jolt-face",
            "active": "p1",
            "p1": {
                "hand": [{ "def": JOLT, "radiant": jolt_radiant }],
                "backrow": [{ "def": CURRENT, "radiant": current_radiant, "faceUp": true }],
                "library": ["core-005", "core-005"],
                "mana": 10,
            },
            "p2": { "library": ["core-005", "core-005"], "field": [FRIEND] },
        }));
        let numbers: indexmap::IndexMap<String, i32> = serde_json::from_value(stamp()).expect("a stamp");
        built.state_mut().players[PlayerId::P1].hand[0].stamped = Some(numbers);
        built.state_mut().players[PlayerId::P1].hand[0].fixed_x = Some(STAMPED_COST);
        let state = built.state().clone();
        let mine = jackioh_engine::view_for(&state, PlayerId::P1);
        let jackioh_engine::wire::HandView::Cards(hand) = &mine.you.hand else {
            panic!("the owner reads it")
        };
        let id = hand[0].instance_id.clone();
        assert_eq!(
            hand[0].spell_damage,
            Some(raise),
            "the view sends the Spell Damage a cast adds"
        );
        let faces = view_faces(mine);
        let spans = &faces[&id].text.spans;
        let heal = if jolt_radiant {
            2 * STAMPED_HEAL
        } else {
            STAMPED_HEAL
        };
        assert_eq!(
            words(spans),
            format!("Costs (3). Deal {face_damage} damage and heal your hero by {heal}.")
        );
        let raised: Vec<(String, Option<i32>)> = flatten(spans)
            .into_iter()
            .filter_map(|span| match span {
                Span::Number {
                    key, spell_damage, ..
                } if spell_damage.is_some() => Some((key.clone(), *spell_damage)),
                _ => None,
            })
            .collect();
        assert_eq!(
            raised,
            [("damage".to_string(), Some(raise))],
            "only the damage is marked raised"
        );
        // The face is what the cast deals.
        let jolt = built.hand(PlayerId::P1).remove(0);
        built.play(&jolt, json!({ "targets": pick::hero(PlayerId::P2) }));
        built.expect_health(PlayerId::P2, HERO - face_damage);
    }
}

/// A stamped Jolt with no Spell Damage in play reads its stamped damage as before, with no raise marked.
#[test]
fn r8393000_a_stamped_second_jolt_with_no_spell_damage_reads_its_stamped_damage() {
    use jackioh_engine::testkit::scenario;

    ready();
    let mut built = scenario(json!({
        "seed": "r8393000-jolt-plain",
        "active": "p1",
        "p1": { "hand": [JOLT], "library": ["core-005", "core-005"] },
        "p2": { "library": ["core-005", "core-005"] },
    }));
    let numbers: indexmap::IndexMap<String, i32> = serde_json::from_value(stamp()).expect("a stamp");
    built.state_mut().players[PlayerId::P1].hand[0].stamped = Some(numbers);
    let mine = jackioh_engine::view_for(built.state(), PlayerId::P1);
    let jackioh_engine::wire::HandView::Cards(hand) = &mine.you.hand else {
        panic!("the owner reads it")
    };
    assert_eq!(hand[0].spell_damage, None);
    let id = hand[0].instance_id.clone();
    let faces = view_faces(mine);
    assert!(words(&faces[&id].text.spans).contains("Deal 9 damage"));
}

/// R63: a hit of 0 gets no Spell Damage, so a Jolt stamped with damage 0 (made from a 0-Attack Unit) while
/// Alternating Current is face up reads 0, sends no raise, marks nothing, and deals 0.
#[test]
fn r8393000_a_stamped_second_jolt_with_zero_damage_reads_no_raise() {
    use jackioh_engine::testkit::{pick, scenario};

    const CURRENT: &str = "vainglorious-062";
    const FRIEND: &str = "core-008";
    const HERO: i32 = 30;
    ready();
    let mut built = scenario(json!({
        "seed": "r8393000-jolt-zero",
        "active": "p1",
        "p1": {
            "hand": [JOLT],
            "backrow": [{ "def": CURRENT, "faceUp": true }],
            "library": ["core-005", "core-005"],
            "mana": 10,
        },
        "p2": { "library": ["core-005", "core-005"], "field": [FRIEND] },
    }));
    let numbers: indexmap::IndexMap<String, i32> =
        serde_json::from_value(json!({ "cost": STAMPED_COST, "damage": 0, "heal": STAMPED_HEAL }))
            .expect("a stamp");
    built.state_mut().players[PlayerId::P1].hand[0].stamped = Some(numbers);
    built.state_mut().players[PlayerId::P1].hand[0].fixed_x = Some(STAMPED_COST);
    let state = built.state().clone();
    let mine = jackioh_engine::view_for(&state, PlayerId::P1);
    let jackioh_engine::wire::HandView::Cards(hand) = &mine.you.hand else {
        panic!("the owner reads it")
    };
    assert_eq!(hand[0].spell_damage, None, "a hit of 0 takes no Spell Damage");
    let id = hand[0].instance_id.clone();
    let faces = view_faces(mine);
    let spans = &faces[&id].text.spans;
    assert!(words(spans).contains("Deal 0 damage"), "{}", words(spans));
    assert!(
        flatten(spans).into_iter().all(|span| !matches!(
            span,
            Span::Number {
                spell_damage: Some(_),
                ..
            }
        )),
        "nothing is marked raised"
    );
    let jolt = built.hand(PlayerId::P1).remove(0);
    built.play(&jolt, json!({ "targets": pick::hero(PlayerId::P2) }));
    built.expect_health(PlayerId::P2, HERO);
}

/// R5050000: `MINER_IDS`, gear that prints no Weapon tag, is the catalog's "Miner mk" cards.
#[test]
fn r5050000_the_miners_that_count_as_gear_are_the_catalogs() {
    ready();
    let mut miners: Vec<&str> = registered_catalog()
        .iter()
        .filter(|(_, def)| def.name.starts_with("Miner mk"))
        .map(|(id, _)| id.as_str())
        .collect();
    miners.sort_unstable();
    assert_eq!(miners, jackioh_shared::face::fused::MINER_IDS);
}

/// R9596000: a made-up language's card words, under a tag whose own data is not read here.
fn made_up() -> Language {
    Language::parse(
        r#"{
            "locale": "pt-BR",
            "terms": {
                "types": { "Spell": "Magio" },
                "fusedName": "{word} kunigita",
                "radiantName": "{name} brila"
            },
            "sentences": { "{who} drew a {card} card": "{who} prenis karton {card}", "You": "Vi", "Quest complete": "" },
            "cards": {
                "core-001": { "name": "Granda D", "base": "Aŭro: +{attack}/+{armor}.", "radiant": "Aŭro: +{attack}/+{armor}." },
                "core-019": { "name": "Meza Minaco", "base": "Moko" },
                "classicplus-036": {
                    "name": "Elvoki Ostojn",
                    "base": "Miksu {count|Osta Ŝtormo|Ostaj Ŝtormoj}. +{paidCount}.",
                    "radiant": "Miksu {count|Osta Ŝtormo brila|Ostaj Ŝtormoj brilaj}. +{paidCount}."
                },
                "classicplus-036-1": { "name": "Osta Ŝtormo" }
            }
        }"#,
    )
    .expect("a language")
}

fn in_made_up(source: Value) -> FaceModel {
    ready();
    let request: FaceCall =
        serde_json::from_value(json!({ "call": "card", "locale": "pt-BR", "source": source }))
            .expect("a FaceCall");
    face_of(apply_in(&request, Some(&made_up())))
}

#[test]
fn r9596000_a_flagged_card_is_simplified_chinese_to_every_reader() {
    let read = in_made_up(json!({ "defId": "core-001", "radiant": false, "inPlay": {} }));
    assert_eq!((read.name.as_str(), read.chinese), ("Granda D", None));
    assert_eq!(
        read.english_name.as_deref(),
        Some("Big D-fender"),
        "the art is found by it"
    );
    let flagged = in_made_up(json!({ "defId": "core-001", "radiant": false, "chinese": true, "inPlay": {} }));
    let chinese = in_play("core-001", false, Locale::En, json!({ "chinese": true }));
    assert_eq!((flagged.name, flagged.chinese), (chinese.name, Some(true)));
    assert_eq!(flagged.text, chinese.text);
}

#[test]
fn r9596000_a_face_with_no_words_reads_in_english_whole_under_its_own_name() {
    let base = in_made_up(json!({ "defId": "core-019", "radiant": false }));
    assert_eq!(base.text.full, "Moko");
    let radiant = in_made_up(json!({ "defId": "core-019", "radiant": true }));
    let english = printed("core-019", true, Locale::En);
    assert_eq!(radiant.name, "Meza Minaco");
    assert_eq!(
        radiant.text, english.text,
        "words, bold terms and Radiant marks alike"
    );
    let missing = in_made_up(json!({ "defId": "core-020", "radiant": false }));
    assert_eq!(
        (missing.name.as_str(), missing.text.full.as_str()),
        ("Pointmaster", "Rush, First Strike")
    );
    assert_eq!(missing.type_line, "Unit");
}

#[test]
fn r5375000_a_crowded_tag_row_takes_the_languages_own_short_forms() {
    ready();
    let chips = |id: &str| -> Vec<(String, String)> {
        let request: FaceCall = serde_json::from_value(
            json!({ "call": "card", "locale": "es", "source": { "defId": id, "radiant": false } }),
        )
        .expect("a FaceCall");
        let own = Language::parse(
            r#"{ "locale": "es", "terms": {
                "tags": { "Human": "Humano", "Felinor": "Felinor", "Catalyst": "Catalizador" },
                "tagsShort": { "Human": "Hum", "Catalyst": "Cata", "Acclaimed": "" }
            } }"#,
        )
        .expect("a language");
        let face = face_of(apply_in(&request, Some(&own)));
        face.tag_chips
            .into_iter()
            .map(|chip| (chip.text, chip.full))
            .collect()
    };
    let pair = |text: &str, full: &str| (text.to_string(), full.to_string());
    // Profe Yates: a tag with no short form of the language's own prints its whole word, never English's "Accl".
    assert_eq!(
        chips("stinkyscapeplus-004"),
        [
            pair("Hum", "Humano"),
            pair("Felinor", "Felinor"),
            pair("Cata", "Catalizador"),
            pair("Acclaimed", "Acclaimed")
        ]
    );
    assert_eq!(
        chips("core-001"),
        [pair("Humano", "Humano")],
        "one chip prints whole"
    );
}

#[test]
fn r9596000_a_past_versions_name_keeps_its_version() {
    use jackioh_shared::face::{chinese::shown_name, language::CardWords};
    let past = in_made_up(json!({ "defId": "core-001", "radiant": false, "inPlay": { "past": "v0.6.7b" } }));
    assert_eq!(past.name, "Granda D [v0.6.7b]");
    // Under its own id its rules may differ from the card's, so they read in English.
    let id = jackioh_engine::catalog::past_ids_of("core-013")
        .pop()
        .expect("a past");
    let version = id.split_once('@').expect("a past id").1;
    let def = jackioh_engine::catalog::find_def(None, &id).expect("its definition");
    let mut language = made_up();
    language.cards.insert(
        "core-013".to_string(),
        CardWords {
            name: Some("Nova Nomo".to_string()),
            base: Some("Novaj vortoj.".to_string()),
            ..CardWords::default()
        },
    );
    let tongue = Tongue::Other(&language);
    assert_eq!(
        shown_name(&id, Some(def), tongue),
        format!("Nova Nomo [{version}]")
    );
    assert_eq!(tongue.def(def).base.text, def.base.text);
}

#[test]
fn r9596000_a_text_agrees_with_its_number_and_links_the_cards_it_names() {
    let face = |radiant: bool| in_made_up(json!({ "defId": "classicplus-036", "radiant": radiant }));
    assert_eq!(face(false).type_line, "Magio");
    let plain = in_made_up(
        json!({ "defId": "classicplus-036", "radiant": false, "inPlay": { "params": { "count": 1 } } }),
    );
    fn link(spans: &[Span]) -> Option<(String, bool)> {
        spans.iter().find_map(|span| match span {
            Span::Card { def_id, radiant, .. } => Some((def_id.clone(), *radiant)),
            Span::Mark { children, .. } => link(children),
            _ => None,
        })
    }
    let linked = |face: &FaceModel| link(&face.text.spans);
    assert!(
        plain.text.full.starts_with("Miksu 1 Osta Ŝtormo."),
        "{}",
        plain.text.full
    );
    assert_eq!(linked(&plain), Some(("classicplus-036-1".to_string(), false)));
    let many = in_made_up(
        json!({ "defId": "classicplus-036", "radiant": false, "inPlay": { "params": { "count": 2 } } }),
    );
    assert!(
        many.text.full.starts_with("Miksu 2 Ostaj Ŝtormoj."),
        "{}",
        many.text.full
    );
    let radiant = in_made_up(
        json!({ "defId": "classicplus-036", "radiant": true, "inPlay": { "params": { "count": 1 } } }),
    );
    assert_eq!(linked(&radiant), Some(("classicplus-036-1".to_string(), true)));
}

#[test]
fn r9596000_a_fused_text_is_english_unless_every_part_has_the_face() {
    ready();
    let catalog = registered_catalog();
    let fused = |parts: [&str; 2]| {
        let mut def = catalog[parts[0]].clone();
        def.id = "fused-made-up".to_string();
        def.params = None;
        def.ingredients =
            serde_json::from_value(json!([{ "defId": parts[0] }, { "defId": parts[1] }])).expect("parts");
        def.base.text = parts.map(|id| catalog[id].base.text.clone()).join("\n");
        def.radiant.text = parts.map(|id| catalog[id].radiant.text.clone()).join("\n");
        def
    };
    let language = made_up();
    let whole = Tongue::Other(&language).def(&fused(["core-001", "core-019"]));
    assert_eq!(whole.base.text, "Aŭro: +{attack}/+{armor}.\nMoko");
    let half = fused(["core-001", "core-019"]);
    assert_eq!(
        whole.radiant.text, half.radiant.text,
        "one part has no Radiant face"
    );
    let other = fused(["core-001", "core-020"]);
    assert_eq!(Tongue::Other(&language).def(&other).base.text, other.base.text);
}

/// Mr. Vanilla (core-008) prints no text, so no words of his are missing, whatever the language's file says.
#[test]
fn r9596000_a_fused_part_that_prints_no_text_lacks_no_words() {
    ready();
    let catalog = registered_catalog();
    assert_eq!(
        (
            catalog["core-008"].base.text.as_str(),
            catalog["core-008"].radiant.text.as_str()
        ),
        ("", "")
    );
    let shown = |parts: [&str; 2], radiant: bool| {
        let mut def = catalog[parts[0]].clone();
        def.id = format!("t-1:{}+{}", parts[0], parts[1]);
        def.params = None;
        def.ingredients =
            serde_json::from_value(json!([{ "defId": parts[0] }, { "defId": parts[1] }])).expect("parts");
        def.base.text = parts.map(|id| catalog[id].base.text.clone()).join("\n");
        def.radiant.text = parts.map(|id| catalog[id].radiant.text.clone()).join("\n");
        in_made_up(json!({ "defId": def.id, "def": def, "radiant": radiant }))
            .text
            .full
    };
    assert_eq!(shown(["core-019", "core-008"], false).trim_end(), "Moko");
    assert_eq!(shown(["core-008", "core-019"], false).trim_start(), "Moko");
    // Each part's own numbers still fill its words (R5049000).
    for radiant in [false, true] {
        assert_eq!(shown(["core-001", "core-008"], radiant).trim_end(), {
            let alone = in_made_up(json!({ "defId": "core-001", "radiant": radiant }));
            alone.text.full
        });
    }
    let english = shown(["core-019", "core-008"], true);
    assert!(
        !english.contains("Moko"),
        "core-019 has no Radiant words: {english}"
    );
}

#[test]
fn r9596000_no_sentence_is_half_translated_or_blank() {
    let language = made_up();
    let words = jackioh_shared::face::Words::of(Locale::PtBr, Some(&language));
    assert_eq!(words.say("You drew a Taunt card"), "Vi prenis karton Taunt");
    assert_eq!(
        words.say("Your best friend drew a Taunt card"),
        "Your best friend drew a Taunt card"
    );
    assert_eq!(words.say("Quest complete"), "Quest complete");
    assert_eq!(
        jackioh_shared::face::Words::of(Locale::Es, Some(&language)).say("You"),
        "You"
    );
}

/// A Spanish that says a quest line, with `sentences` beside.
fn spanish(sentences: &[(&str, &str)]) -> Language {
    let sentences: serde_json::Map<String, Value> = sentences
        .iter()
        .map(|(english, own)| ((*english).to_string(), json!(own)))
        .collect();
    let quest = json!({
        "lead": "Misión: ", "before": "Etapa ", "middle": ", ", "stop": ". ", "reward": "Recompensa: ",
        "count": [" (", ")"]
    });
    let words = "Misión: Supera cada prueba.\nRecompensa: La siguiente.";
    let file = json!({
        "locale": "es",
        "terms": { "quest": quest },
        "sentences": sentences,
        "cards": { "vainglorious-096": { "base": words, "radiant": words } }
    });
    Language::parse(&file.to_string()).expect("a language")
}

const QUEST_FRAME: (&str, &str) = ("Quest: {text} ({progress})", "Misión: {text} ({progress})");

const STAGE_FRAME: (&str, &str) = ("Stage {n} of {of}, {name}", "Etapa {n} de {of}, {name}");

const STAGE_NAME: (&str, &str) = ("The First Trial", "La primera prueba");

const GOAL: (&str, &str) = ("Destroy 3 Units", "Destruye 3 Unidades");

const REWARD: (&str, &str) = ("Draw a card", "Roba una carta");

/// The Quest badges' words, then the quest box.
fn quest_in(language: Option<&Language>, stages: bool) -> (Vec<String>, FaceModel) {
    ready();
    let open = json!([{ "id": "q", "text": GOAL.0, "progress": 1, "goal": 3, "rewards": [] }]);
    let mut quest = json!({ "open": open, "auras": [] });
    if stages {
        quest["stages"] = json!([
            { "name": STAGE_NAME.0, "state": "current", "goals": [GOAL.0], "reward": REWARD.0 },
            { "name": "The Second Trial", "state": "upcoming", "goals": ["Pass"], "reward": "Win" }
        ]);
    }
    let locale = if language.is_some() { "es" } else { "en" };
    let request: FaceCall = serde_json::from_value(json!({
        "call": "card", "locale": locale,
        "source": { "defId": "vainglorious-096", "radiant": false, "inPlay": { "quest": quest } }
    }))
    .expect("a FaceCall");
    let face = face_of(apply_in(&request, language));
    let said = face.badges.iter().map(|badge| badge.words.clone()).collect();
    (said, face)
}

#[test]
fn r9596000_a_quest_reads_in_one_language_whole() {
    let all = [QUEST_FRAME, STAGE_FRAME, STAGE_NAME, GOAL, REWARD];
    let (badges, face) = quest_in(Some(&spanish(&all)), true);
    assert_eq!(
        badges,
        [
            "Misión: Destruye 3 Unidades (1/3)",
            "Etapa 1 de 2, La primera prueba"
        ]
    );
    assert_eq!(
        face.quest_box.expect("a box").text.full,
        "Etapa 1 de 2, La primera prueba. Misión: Destruye 3 Unidades (1/3). Recompensa: Roba una carta."
    );
    let (english, plain) = quest_in(None, true);
    assert_eq!(
        english,
        ["Quest: Destroy 3 Units (1/3)", "Stage 1 of 2, The First Trial"]
    );
    // Any one sentence missing, a frame or what stands in it, and all it would have been said with is English.
    for (at, own_badge) in [(0, 1), (1, 0), (2, 0), (3, 1)] {
        let mut some = all.to_vec();
        some.remove(at);
        let (said, face) = quest_in(Some(&spanish(&some)), true);
        assert_eq!(
            said[1 - own_badge],
            english[1 - own_badge],
            "without {:?}",
            all[at]
        );
        assert_eq!(said[own_badge], badges[own_badge], "without {:?}", all[at]);
        assert_eq!(face.quest_box, plain.quest_box, "without {:?}", all[at]);
    }
    let (said, face) = quest_in(Some(&spanish(&all[..4])), true);
    assert_eq!(said, badges, "no badge says the reward");
    assert_eq!(face.quest_box, plain.quest_box);
}

#[test]
fn r9596000_a_tuning_and_a_values_title_read_in_one_language_whole() {
    ready();
    let read = |sentences: &[(&str, &str)]| {
        let source = json!({
            "defId": "vainglorious-096", "radiant": false,
            "inPlay": {
                "tuning": { "attack": 2 },
                "preview": [{ "label": "cards drawn", "value": 3 }]
            }
        });
        let request: FaceCall =
            serde_json::from_value(json!({ "call": "card", "locale": "es", "source": source }))
                .expect("a FaceCall");
        face_of(apply_in(&request, Some(&spanish(sentences))))
    };
    let frame = ("{verdict}: {changes}", "{verdict}: {changes}");
    let (verdict, change) = (("Buffed", "Mejorada"), ("{delta} Attack", "{delta} de Ataque"));
    let title = ("{label}: currently {value}", "{label}: ahora {value}");
    let summary = |sentences: &[(&str, &str)]| read(sentences).tuning.expect("a tuning").summary;
    assert_eq!(summary(&[frame, verdict, change]), "Mejorada: +2 de Ataque");
    assert_eq!(summary(&[frame, change]), "Buffed: +2 Attack");
    assert_eq!(summary(&[frame, verdict]), "Buffed: +2 Attack");
    let titles: Vec<String> = read(&[title])
        .text
        .spans
        .iter()
        .filter_map(|span| match span {
            Span::Value { title, .. } => Some(title.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(titles, ["cards drawn: currently 3"], "its label has no Spanish");
}

/// The cards a span list names: the words, the card's id and whether its Radiant face.
fn named_cards(spans: &[Span]) -> Vec<(String, String, bool)> {
    flatten(spans)
        .into_iter()
        .filter_map(|span| match span {
            Span::Card {
                def_id,
                radiant,
                children,
            } => Some((words(children), def_id.clone(), *radiant)),
            _ => None,
        })
        .collect()
}

/// R9650000: VG #81's Radiant face shortens four of its five names, and each is a reference still.
#[test]
fn r9650000_a_shortened_name_is_a_reference_to_the_card_it_stands_for() {
    let named = |id: &str, radiant: bool, locale: Locale| {
        named_cards(&printed(id, radiant, locale).short.expect("written words").spans)
    };
    let is = |words: &str, id: &str, radiant: bool| (words.to_string(), id.to_string(), radiant);
    assert_eq!(
        named("vainglorious-081", true, Locale::En),
        vec![
            is("Mimicked Frost Lich", "vainglorious-081-1", true),
            is("Shadowreaper", "vainglorious-081-3", true),
            is("The Hollow", "vainglorious-081-4", true),
            is("Bloodreaver", "vainglorious-081-5", true),
            is("Deathstalker", "vainglorious-097-2", true),
        ],
        "each is the Radiant token its whole text says"
    );
    assert_eq!(
        named("meditative-045", false, Locale::En),
        vec![is("Prime", "meditative-045-1", false)]
    );
    assert!(
        named("vainglorious-163", true, Locale::En).contains(&is("Grumpjaw", "vainglorious-035", true)),
        "a whole name later in the list is Radiant too"
    );
    assert_eq!(
        named("felinorsvshumans-074", true, Locale::ZhCn).last(),
        Some(&is("至尊伊乐", "felinorsvshumans-074-1", true)),
        "a Chinese short name is one too"
    );
}

/// R9650000: every short name a form lists is one its words print and link, to a card its `refs` list.
#[test]
fn r9650000_every_short_name_listed_is_linked_in_its_words() {
    use jackioh_shared::face::data::{SHORT_FORMS, ShortForm};
    ready();
    let mut listed = 0;
    for (id, (base, radiant)) in SHORT_FORMS {
        for (form, on_radiant) in [(base, false), (radiant, true)] {
            let Some(ShortForm::Written { zh, names, .. }) = form else {
                continue;
            };
            let mut linked = Vec::new();
            for locale in [Locale::En, Locale::ZhCn] {
                if locale == Locale::ZhCn && zh.is_none() {
                    continue;
                }
                let face = printed(id, on_radiant, locale);
                linked.extend(named_cards(&face.short.expect("written words").spans));
            }
            for (name, card) in *names {
                listed += 1;
                assert!(
                    linked.iter().any(|(words, to, _)| words.trim_end_matches('s')
                        == name.trim_end_matches('s')
                        && to == card),
                    "{id} {on_radiant}: {name:?} links no {card} in {linked:?}"
                );
            }
        }
    }
    assert!(listed > 0, "PREMISE: some form lists a short name");
}

/// The words of `spans` outside every reference, a break where each stood.
fn outside_references(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|span| match span {
            Span::Card { .. } => "\n".to_string(),
            Span::Keyword { children, .. } | Span::Mark { children } => outside_references(children),
            other => words(std::slice::from_ref(other)),
        })
        .collect()
}

/// `text` as words with no plural ending, so "Books of Flame" reads as Book of Flame.
fn stems(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '-'))
        .filter(|word| !word.is_empty())
        .map(|word| {
            word.strip_suffix("es")
                .or(word.strip_suffix('s'))
                .unwrap_or(word)
                .to_string()
        })
        .collect()
}

/// The shorter names a name could go by: each run of its words, short of all, from one capital to another.
fn pieces(name: &str) -> Vec<Vec<String>> {
    let all = stems(name);
    let capital = |word: &String| word.chars().next().is_some_and(char::is_uppercase);
    let mut out = Vec::new();
    for from in 0..all.len() {
        for to in from + 1..=all.len() {
            let run = &all[from..to];
            if run.len() < all.len() && run != ["The"] && capital(&run[0]) && capital(&run[run.len() - 1]) {
                out.push(run.to_vec());
            }
        }
    }
    out
}

/// R9650000: written words that print a piece of a name their face links nowhere list it in `names`, so a
/// shortened name is never plain text. A piece two of the card's names share ("Minion") names no one card.
#[test]
fn r9650000_no_written_words_shorten_a_name_without_saying_whose() {
    use jackioh_shared::face::data::{SHORT_FORMS, ShortForm};
    /// (card, piece): words that say something else than the card. Viola's are two of her Heroic options.
    const SAYS_SOMETHING_ELSE: &[(&str, &str)] =
        &[("vainglorious-054", "Harmony"), ("vainglorious-054", "Discord")];
    assert!(
        pieces("Mimicked The Hollow").contains(&stems("The Hollow")),
        "PREMISE"
    );
    assert!(
        pieces("Glitch in the System").contains(&stems("Glitches")),
        "PREMISE"
    );
    ready();
    let catalog = registered_catalog();
    let mut plain = Vec::new();
    for (id, (base, radiant)) in SHORT_FORMS {
        let refs = catalog
            .get(*id)
            .and_then(|def| def.refs.clone())
            .unwrap_or_default();
        let names: Vec<(&String, &String)> = refs
            .iter()
            .filter_map(|to| catalog.get(to).map(|def| (to, &def.name)))
            .collect();
        for (form, on_radiant) in [(base, false), (radiant, true)] {
            if !matches!(form, Some(ShortForm::Written { .. })) {
                continue;
            }
            let short = printed(id, on_radiant, Locale::En).short.expect("written words");
            let linked = named_cards(&short.spans);
            let rest = stems(&outside_references(&short.spans));
            for (to, name) in &names {
                if linked.iter().any(|(_, card, _)| card == *to) {
                    continue;
                }
                for piece in pieces(name) {
                    let shared = names.iter().any(|(other, theirs)| {
                        other != to && stems(theirs).windows(piece.len()).any(|run| run == piece)
                    });
                    let words = piece.join(" ");
                    if !shared
                        && rest.windows(piece.len()).any(|run| run == piece)
                        && !SAYS_SOMETHING_ELSE.contains(&(*id, words.as_str()))
                    {
                        plain.push(format!("{id} {on_radiant}: {words:?} of {name}"));
                    }
                }
            }
        }
    }
    assert!(plain.is_empty(), "names shortened with no card given: {plain:#?}");
}

/// The terms a text prints in bold, as their id, their words and their entry's label and rule.
fn bold(spans: &[Span]) -> Vec<[String; 4]> {
    flatten(spans)
        .into_iter()
        .filter_map(|span| match span {
            Span::Keyword { entry, children } => Some([
                entry.id.clone(),
                words(children),
                entry.label.clone(),
                entry.rule.clone(),
            ]),
            _ => None,
        })
        .collect()
}

fn as_written(terms: &[[&str; 4]]) -> Vec<[String; 4]> {
    terms.iter().map(|term| term.map(str::to_string)).collect()
}

const CRY_RULE: &str = "When you play this card or an effect casts it. Never when it enters play otherwise";
const RUSH_RULE: &str = "May attack units, not heroes, on summon turn";

/// A small language for R10101000: a spelling beside a label, a term with no rule, and words that only look
/// like terms.
fn with_keywords() -> Language {
    Language::parse(
        &json!({
            "locale": "pt-BR",
            "terms": {
                "keywords": { "Rush": "Kuro" },
                "glossary": { "Cry": "Krio", "Rush": "Kuro", "Taunt": "Moko", "Overload": "Troŝarĝo" },
                "spellings": { "Cry": ["Kriu"] }
            },
            "sentences": { CRY_RULE: "Kiam vi ludas la karton", RUSH_RULE: "Rajtas ataki tuj" },
            "cards": {
                "core-002": { "base": "Kriu: Kriuĉa Moko detruas unu. Troŝarĝo ({mana})." },
                "core-015": { "base": "Kriu: Alvoku Kuro Ĵetono." },
                "core-t-rush": { "name": "Kuro Ĵetono" }
            }
        })
        .to_string(),
    )
    .expect("a language")
}

fn in_keywords(source: Value) -> FaceModel {
    ready();
    let request: FaceCall =
        serde_json::from_value(json!({ "call": "card", "locale": "pt-BR", "source": source }))
            .expect("a FaceCall");
    face_of(apply_in(&request, Some(&with_keywords())))
}

#[test]
fn r10101000_a_keyword_is_bold_with_its_rule_in_the_readers_language() {
    let face = in_keywords(json!({ "defId": "core-002", "radiant": false }));
    let cry = ["Cry", "Kriu:", "Krio", "Kiam vi ludas la karton"];
    let overload = [
        "Overload",
        "Troŝarĝo",
        "Overload",
        "You have that much less mana next turn",
    ];
    assert_eq!(
        bold(&face.text.spans),
        as_written(&[cry, overload]),
        "not inside a longer word, nor a term its English does not mark; no rule, so its entry is English whole"
    );
    assert_eq!(words(&face.text.spans), face.text.full);

    let linked = in_keywords(json!({ "defId": "core-015", "radiant": false }));
    assert_eq!(
        bold(&linked.text.spans),
        as_written(&[cry]),
        "a term inside a linked name is plain"
    );
    let unlinked = linked.text.unlinked.expect("the text with no link");
    let rush = ["Rush", "Kuro", "Kuro", "Rajtas ataki tuj"];
    assert_eq!(bold(&unlinked), as_written(&[cry, rush]));

    let gained = in_keywords(json!({
        "defId": "core-015",
        "radiant": false,
        "inPlay": { "handKeywords": [{ "kind": "Rush" }, { "kind": "Armor", "n": 2 }] }
    }));
    assert_eq!(gained.gained_line.full, "Kuro, Armor 2");
    let armor = ["Armor", "Armor 2", "Armor", "Reduce each damage instance by X"];
    assert_eq!(bold(&gained.gained_line.spans), as_written(&[rush, armor]));
}

/// R1301: a card the Meditative mechanic flags is Chinese to every reader, its terms and their rules too.
#[test]
fn r10101000_a_flagged_card_bolds_its_chinese_for_an_english_reader() {
    let face = in_play("stinkyscape-082", false, Locale::En, json!({ "chinese": true }));
    let terms = bold(&face.text.spans);
    let of = |id: &str| {
        let [_, written, label, rule] = terms
            .iter()
            .find(|term| term[0] == id)
            .unwrap_or_else(|| panic!("{id} in {terms:?}"));
        (written.as_str(), label.as_str(), rule.as_str())
    };
    assert_eq!(of("Armor"), ("护甲2", "护甲", "每次受到的伤害减少X点"));
    let (written, label, rule) = of("Cry");
    assert_eq!((written, label), ("战吼：", "战吼"));
    assert!(rule.starts_with("当你打出这张牌"), "{rule}");
    let read = printed("stinkyscape-082", false, Locale::ZhCn);
    assert_eq!(bold(&read.text.spans), terms, "as a reader of Chinese sees it");
}

/// R9596000: what reads in English is English whole.
#[test]
fn r10101000_a_face_left_in_english_keeps_english_terms_and_rules() {
    let english = printed("core-019", false, Locale::En);
    let face = in_keywords(json!({ "defId": "core-019", "radiant": false }));
    assert!(!bold(&english.text.spans).is_empty());
    assert_eq!(face.text, english.text);

    // A rolled Heroic Power's words stay in the English reader's language on a flagged card.
    let power = |chinese: bool| {
        let play = json!({ "power": { "name": "recruit" } });
        in_play(
            "core-098",
            false,
            Locale::En,
            json!({ "chinese": chinese, "inPlay": play }),
        )
        .text
    };
    assert!(!bold(&power(false).spans).is_empty());
    assert_eq!(power(true).full, power(false).full);
    assert_eq!(bold(&power(true).spans), bold(&power(false).spans));
}

/// A gained keyword's line marks what the words of the line would: each keyword, whole.
#[test]
fn r10101000_an_english_gained_line_marks_each_keyword_as_its_text_does() {
    ready();
    use jackioh_shared::face::spans::{keyword_line, rich_words};
    use jackioh_shared::face::{Tongue, Words};
    let all: Vec<(KeywordKind, String)> = KeywordKind::ALL
        .iter()
        .filter(|kind| !KeywordKind::RETIRED.contains(kind))
        .map(|kind| (*kind, kind.as_str().to_string()))
        .collect();
    let line = keyword_line(&all, ", ", Tongue::English);
    assert_eq!(line, rich_words(&line.full, Words::new(Locale::En)));
}
