//! The face model (`src/face/`, #3106): a card's face as the web's tests held it before the model moved here,
//! in both locales, through the one function behind the `face` body (`apply`), as a host calls it: JSON in,
//! JSON out. A face reads as it always has; these tests are what says so.

use jackioh_engine::catalog::registered_catalog;
use jackioh_engine::wire::PlayerId;
use jackioh_engine::wire::{Keyword, KeywordKind, keyword_key};
use jackioh_shared::face::{FaceAnswer, FaceCall, FaceModel, Locale, Span, apply};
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
    }
}

/// A card as printed, the way the collection asks for it.
fn printed(id: &str, radiant: bool, locale: Locale) -> FaceModel {
    ready();
    face_of(call(
        json!({ "call": "card", "locale": locale_name(locale), "source": { "defId": id, "radiant": radiant } }),
    ))
}

/// A card in a game: `in_play` is what the view says of it.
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

/// The plain words of spans: every kind's text, nested.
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

/// What stands inside the first `mark` span of each top-level mark, in order.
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
    // The Stinkyscape balance pass (#3125) gave Core #20 Rush and one attack less.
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
    // The English face rides along, never printed: the glossary finds its terms there.
    assert_eq!(
        face.english_text.as_deref(),
        Some("Aura: Your Units in Defense Position have +2 Armor.")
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
    // The reader's own words around it stay English.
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
    // A badge's states name their glossary terms, after the text's and the keywords'.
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

/// A game, as a host's server would present it: the first seat's view after the game begins.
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
        artifacts: None,
        deck_order: None,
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
    // The other seat's hand is a count: no instance of it has a face, so none can be named.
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
    // Core #15 summons a Rush Token: the reference holds "Rush Token", which names a card, not the keyword.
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
    // A face that names no card has no second reading.
    assert!(printed("core-020", false, Locale::En).text.unlinked.is_none());
}

// ---- The Stinkyscape balance pass (#3125, ported from the web's TypeScript face code) --------------------

/// The catalog's definition of `id`.
fn catalog_def(id: &str) -> jackioh_engine::wire::CardDef {
    ready();
    registered_catalog()
        .get(id)
        .unwrap_or_else(|| panic!("the catalog has no {id}"))
        .clone()
}

/// `ingredients` fused as the engine's Fuse builds one: the id spells them (a fusion in parentheses, R179), the
/// name joins theirs, and the definition lists them (R468).
fn fused(n: u32, ingredients: &[&jackioh_engine::wire::CardDef]) -> jackioh_engine::wire::CardDef {
    let spelled: Vec<String> = ingredients
        .iter()
        .map(|def| {
            if def.ingredients.is_some() {
                format!("({})", def.id)
            } else {
                def.id.clone()
            }
        })
        .collect();
    let mut def = ingredients[0].clone();
    def.id = format!("t-{n}:{}", spelled.join("+"));
    def.index = def.id.clone();
    def.name = ingredients
        .iter()
        .map(|def| def.name.as_str())
        .collect::<Vec<_>>()
        .join(" + ");
    def.ingredients = Some(
        ingredients
            .iter()
            .map(|def| jackioh_engine::wire::FusedIngredient {
                def_id: def.id.clone(),
                radiant: None,
            })
            .collect(),
    );
    def
}

/// A fused definition as a face source: the view carries the definition it names (R243).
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
    let once = fused(1, &[&hull, &catalog_def(MINER)]);
    assert_eq!(once.name, "Dormant Starship + Miner mk1");
}

#[test]
fn r3045000_a_starship_keeps_the_hulls_name_in_english() {
    let hull = catalog_def(HULL);
    let once = fused(1, &[&hull, &catalog_def(MINER)]);
    let twice = fused(2, &[&once, &catalog_def(BEAM)]);
    let pieces = json!([{ "defId": MINER, "radiant": false }, { "defId": BEAM, "radiant": false }]);
    for def in [&once, &twice] {
        // The view says it is a Starship: the hull's name; a launched one keeps the name it launched under.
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
        // A fused definition holding the hull is named for it where no view says it is a Starship.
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
    let once = fused(1, &[&hull, &catalog_def(MINER)]);
    let mut hidden = fused(2, &[&once, &catalog_def(BEAM)]);
    hidden.id = "t-9:#0123456789abcdef".to_string();
    hidden.ingredients = Some(vec![
        jackioh_engine::wire::FusedIngredient {
            def_id: "t-8:#fedcba9876543210".to_string(),
            radiant: None,
        },
        jackioh_engine::wire::FusedIngredient {
            def_id: BEAM.to_string(),
            radiant: None,
        },
    ]);
    let in_view = face_of_def(
        &hidden,
        false,
        Locale::En,
        json!({ "inPlay": { "starship": { "pieces": 2, "name": null } } }),
    );
    assert_eq!(in_view.name, "Dormant Starship");
    // With no view to say so, a definition that hides its pieces is named as the engine names it.
    let unseen = face_of_def(&hidden, false, Locale::En, json!({ "inPlay": {} }));
    assert_eq!(unseen.name, hidden.name);
}

#[test]
fn r3045000_the_hull_itself_and_every_other_fusion_are_named_as_they_were() {
    let hull = catalog_def(HULL);
    assert_eq!(
        face_of_def(&hull, false, Locale::En, json!({ "inPlay": {} })).name,
        "Dormant Starship"
    );
    // R5050000: a unit holding gear is named for its host (`r5050000_…` below); two cards that are no gear are not.
    let joined = fused(3, &[&catalog_def("core-011"), &catalog_def("core-020")]);
    assert_eq!(
        face_of_def(&joined, false, Locale::En, json!({ "inPlay": {} })).name,
        format!("{} + Pointmaster", catalog_def("core-011").name)
    );
    assert_eq!(printed("core-020", false, Locale::En).name, "Pointmaster");
}

/// R3941002 (issue #3941): a fused face prints its ingredients' keyword lines as one, at its head, each keyword
/// once, and every other line in its place; a card that is no fusion prints its lines as they are.
/// R4747000: the merged line is in the fixed line order.
#[test]
fn r3941002_a_fused_face_prints_its_ingredients_keyword_lines_as_one() {
    // TG #41 Legacy: Speciesist, whose Cry line has no number (Core #2's gained one in #4353).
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
    let once = fused(1, &[&hull, &catalog_def(MINER)]);
    let twice = fused(2, &[&once, &catalog_def(BEAM)]);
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
    // The ingredients' Chinese words still join in its text, and any other fusion is joined from the names.
    let first = face_of_def(&once, false, Locale::ZhCn, json!({ "inPlay": {} }));
    let parts = [
        printed(HULL, false, Locale::ZhCn),
        printed(MINER, false, Locale::ZhCn),
    ];
    assert_eq!(
        first.text.full,
        format!("{}\n{}", parts[0].text.full, parts[1].text.full)
    );
    // Any other fusion joins its ingredients' Chinese names; R5050000: a unit holding gear is named for its host.
    let both = fused(3, &[&catalog_def("core-011"), &catalog_def("core-020")]);
    let joined = face_of_def(&both, false, Locale::ZhCn, json!({ "inPlay": {} }));
    assert_eq!(
        joined.name,
        format!(
            "{} + {}",
            printed("core-011", false, Locale::ZhCn).name,
            printed("core-020", false, Locale::ZhCn).name
        )
    );
    let equipped = fused(4, &[&catalog_def(BEAM), &catalog_def("core-020")]);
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
    // The Chinese table lost its entry with the English one (crates/cards/chinese-terms.json).
    assert!(jackioh_shared::face::glossary::row_of("Start of game").is_none());
}

#[test]
fn r5721000_cant_be_attacked_is_no_term_in_either_locale() {
    use jackioh_shared::face::glossary::{entry, row_of, terms_in};
    // Evasive replaced it (R3543002): neither the English glossary nor the Chinese table names it any more.
    assert!(entry("Can't be attacked").is_none());
    assert!(row_of("Can't be attacked").is_none());
    let text: Vec<char> = "Can't be attacked".chars().collect();
    assert!(terms_in(&text).is_empty());
    // No catalog face, in either locale, bolds the words as a term: they print as plain text.
    ready();
    for (id, _) in registered_catalog() {
        // Glitch's words are corrupted wherever a lookup answers for it (`face/glitch.rs`).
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
    // Issues #3138, #3139 and #3140, and R3134001's Radiant Cry and Aura.
    let both = [
        "core-065",
        "classicplus-037",
        "meditative-020",
        "meditative-040",
        "meditative-054",
        "meditative-081",
        "meditativeplus-022",
    ];
    // They clamped until issue #3941 wrote each its in-game words (R3941001).
    let written =
        |id: &str, radiant: bool| matches!(short_form_of(id, radiant), Some(ShortForm::Written { .. }));
    for id in both {
        for radiant in [false, true] {
            assert!(written(id, radiant), "{id} {radiant}");
        }
    }
    // Issue #5038 (R5038000) wrote Core #89's hand trigger "While this is in your hand: When a Unit dies, …", a
    // line shorter, and both its faces fit whole again.
    assert_eq!(short_form_of("core-089", false), None);
    assert_eq!(short_form_of("core-089", true), None);
    // Issue #4440 put an Activate in Meditative #9's Cry's place, and both its faces fit whole again.
    assert_eq!(short_form_of("meditative-009", true), None);
    assert_eq!(short_form_of("meditative-009", false), None);
    // Issue #4440's "You have +N mana per turn" put both of Classic #28 Second Wind's faces a line over: each
    // prints words written for it.
    assert!(written("classic-028", false));
    assert!(written("classic-028", true));
    // Issue #3837: Silly Silas's base face gained "Summon this for your opponent." and clamped, and his
    // Radiant face, Crater gone, fit. Issue #4353 took that line off and gave both faces "Float reduces
    // cost.": the base face fits, and the Radiant face prints words written for it.
    assert_eq!(short_form_of("core-052", false), None);
    assert!(written("core-052", true));
    // Training Grounds #38's text is one short line since issue #3139.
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
    // Any other card with a label (Heroic Power's word, say) draws its own art.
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
    // p1 plays S+ #62 Overdrive Projector from hand: a Dormant Field Spell in the backrow.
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

// ---- The view's cards and the face's facts (#3513, the shared crate's eleventh shard) -------------------------

/// A card the view lists in a pile, from its JSON.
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

/// R243: a card an event names that the view still lists is drawn as it stands there, at the view's cost whatever
/// the event's; one the view lists nowhere is its definition, on the face and at the cost the event names.
#[test]
fn r243_a_named_card_the_view_lists_is_drawn_as_it_stands() {
    let view = a_view();
    let jackioh_engine::wire::HandView::Cards(hand) = &view.you.hand else {
        panic!("the viewer sees their own hand")
    };
    // A card of a fixed cost, whose gem prints its number (an X card's prints X).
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

/// R3045000, R243: a fused Dormant Starship an event names, which the view lists nowhere but whose definition it
/// carries, is named for its hull.
#[test]
fn r3045000_a_named_fused_starship_the_view_only_defines_is_named_for_its_hull() {
    let mut view = a_view();
    let ship = fused(31, &[&catalog_def(HULL), &catalog_def(MINER)]);
    view.defs = Some([(ship.id.clone(), ship.clone())].into_iter().collect());
    assert_eq!(
        named_face(&view, named(&ship.id, false, None, None)).name,
        "Dormant Starship"
    );
}

/// #2437, R2179001: a Temporary card the view lists outside a hand carries no count, though the viewer holds cards.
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

/// R43, R243: a Heroic Power the view lists in a pile, with no power on the card, prints the power its hero's list
/// rolled for that instance.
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

/// MD-B15, R923: in play a card's tags are the view's where it gives them (a granted tag), not its definition's.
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

/// R243: a card in play the view gives no keywords of its own (no live stats, none in hand) gains none, its text
/// gone or not.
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

/// A face shortens only the text it prints: in play with other words (its text gone) it has no short form; and
/// only a clamped form clamps.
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

/// R3941001 (issue #3941): a face over the limit prints words written for it, filled as its whole text is, in the
/// collection and in play alike, and its whole text stands beside them. A Radiant face marks what its base
/// face's written words lack (R277).
#[test]
fn r3941001_a_written_face_prints_its_words_filled_and_keeps_its_whole_text() {
    let face = printed("meditative-081", false, Locale::En);
    assert!(face.has_short_form && !face.clamp);
    assert_eq!(
        face.short.as_ref().map(|short| short.full.as_str()),
        Some(
            "Shuffle a copy of this and of each card in your hand into your deck. Draw 1 card.\n\
             Embiggened (+1): Copies 25% Radiant."
        )
    );
    assert!(
        face.text
            .full
            .starts_with("Shuffle a copy of each card in your hand, and of this, into your deck."),
        "{}",
        face.text.full
    );
    // In play, its numbers as printed, it prints the same words (a tuned face prints its whole text, R386).
    let played = in_play("meditative-081", false, Locale::En, json!({}));
    assert_eq!(
        played.short.map(|short| short.full),
        face.short.map(|short| short.full)
    );
    let radiant = printed("stinkyscapeplus-082", true, Locale::En);
    let spans = radiant.short.expect("a written Radiant face").spans;
    assert!(
        marked(&spans).iter().any(|mark| mark.contains("Radiant")),
        "{spans:?}"
    );
}

/// R3941001: a face's written words are its catalog text's, so a face printing other text under the same id (a
/// shipped patch's older face on the Patch notes page, a replay's older catalog) clamps as it did.
#[test]
fn r3941001_an_older_text_of_a_written_face_clamps() {
    let mut older = catalog_def("meditative-081");
    older.base.text = format!("{} Older.", older.base.text);
    let face = face_of_def(&older, false, Locale::En, json!({}));
    assert!(face.clamp && face.short.is_none());
    assert!(
        face_of_def(&catalog_def("meditative-081"), false, Locale::En, json!({}))
            .short
            .is_some()
    );
}

/// R3941001: a face printed in Chinese whose written form has no Chinese words of its own clamps, as it did.
#[test]
fn r3941001_a_chinese_face_without_written_words_clamps() {
    let face = printed("meditative-081", false, Locale::ZhCn);
    assert!(face.has_short_form && face.clamp && face.short.is_none());
}

/// R3941001: a written face prints only the numbers its face declares, so the view fills each one, in either
/// language.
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
            let Some(ShortForm::Written { en, zh }) = form else {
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

/// R5038000: written words keep a whole text's trigger from where the card waits, "While this is in your
/// <zone>: …", word for word, so C+ #37 Wardrum's deck trigger reads in game as M #87 Tatches the Totem's, which
/// prints its whole text. A "While this is in your hand, …" with no colon after the zone is an aura, no trigger.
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
    assert!(
        tatches
            .text
            .full
            .starts_with("While this is in your deck: After you play")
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

/// R3941001: a written face says what the face does in fewer words, never a rule its whole text lacks.
/// Short forms must not mislead on targets, conditions or outcomes.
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

    // C+ #34 Memory Leak: locks only after a Unit or Field Spell is played, not Traps. Since issue #4285
    // took its Crater its base face fits whole, so it prints its own words, which say so.
    let leak_base = printed("classicplus-034", false, Locale::En);
    assert!(leak_base.short.is_none(), "Memory Leak base fits whole");
    let leak_text = leak_base.text.full;
    assert!(
        leak_text.contains("Unit or Field Spell"),
        "Memory Leak base must specify Unit or Field Spell, got: {leak_text}"
    );

    // S #39 The Narcor Project (Radiant): both Narcor and Red Narcor can be discarded for Activate.
    let narcor_radiant = printed("stinkyscape-039", true, Locale::En);
    let narcor_short = narcor_radiant
        .short
        .expect("The Narcor Project radiant has written words")
        .full;
    assert!(
        narcor_short.contains("Discard a Narcor or Red Narcor:"),
        "The Narcor Project radiant must permit either Narcor or Red Narcor, got: {narcor_short}"
    );
}

/// SPEC §6.1 R4747000: a face sorts arriving keywords into the one fixed line order, printing the
/// line, `keywords` and `keywordWords` in that order, paired index for index.
fn r4747000_def_with_line(text: &str) -> Value {
    ready();
    let def = registered_catalog().get("core-003").expect("core-003").clone();
    let mut def = serde_json::to_value(def).expect("a def serializes");
    def["base"]["text"] = Value::from(text);
    def["radiant"]["text"] = Value::from(text);
    // The `keywords` array keeps arrival order (Ranged, Flying, Can't Defend): only the line is
    // written in the fixed order, as the catalog rewrite does.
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
    // Paired index for index: each word is its keyword's own.
    for (keyword, word) in face.keywords.iter().zip(face.keyword_words.iter()) {
        assert_eq!(word, &keyword_key(keyword));
    }
    // In Chinese the words are the table's, in the same order.
    let chinese = r4747000_face(Locale::ZhCn, "Tribute 2, Can't Defend, Flying, Ranged");
    let kinds: Vec<KeywordKind> = chinese.keywords.iter().map(Keyword::kind).collect();
    assert_eq!(
        kinds,
        vec![KeywordKind::CantDefend, KeywordKind::Flying, KeywordKind::Ranged,]
    );
    assert_eq!(chinese.keyword_words, vec!["无法守备", "飞行", "远程"]);
    // Core #3's rewritten Chinese face prints its line in the order too.
    let core = printed("core-003", false, Locale::ZhCn);
    assert_eq!(core.text.full, "无法攻击，无法守备，嘲讽，圣盾，复生");
    assert_eq!(
        core.keyword_words,
        vec!["无法攻击", "无法守备", "嘲讽", "圣盾", "复生"],
    );
}

#[test]
fn r4747000_a_gained_keyword_prints_at_its_place_in_the_order() {
    // Core #3 prints Can't Defend, Taunt, Divine Shield, Reborn; the live view gains Flying.
    let face = in_play(
        "core-003",
        false,
        Locale::En,
        json!({ "live": { "attack": 1, "health": 1, "maxHealth": 1, "keywords": [{ "kind": "Taunt" }, { "kind": "Flying" }, { "kind": "Divine Shield" }, { "kind": "Reborn" }, { "kind": "Can't Defend" }] }, "inPlay": {} }),
    );
    let kinds: Vec<KeywordKind> = face.keywords.iter().map(Keyword::kind).collect();
    // Flying sits at its place in the order, not at the end.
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

// ---- A fused text's numbers (issue #5049) ------------------------------------------------------------------

/// `parts` fused as the Fuse joins them, each on the face `forced` marks (R469): the base face prints a marked
/// part's Radiant text, the Radiant face every part's.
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

/// What each part prints filled with its own numbers, `values` by part, joined as the Fuse joins them.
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

/// R5049000: a fused text's parts each print their own numbers, two that declare one key included (Normal
/// Grape's `amount` 2 and Large Grape's 5, All Purpose Apple's `heal` 2 and Fig of Life's 20), never a
/// placeholder: on the fusion's own face, as a Smoothie's gained text (R4440006), and on the Radiant face a
/// part went in on (R469).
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
    // A Smoothie runs the Fruits' fusion as its text (R4440006): its copy prints the same, with or without the
    // view's numbers, which are each key's first Fruit's (`params_view`), so Fig of Life's heal 20 is its own.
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
    // R469: a part that went in on its Radiant face prints its Radiant numbers on the base face.
    let marked = fused_text(5050, &parts[..2], &[true, false]);
    assert_eq!(
        face_of_def(&marked, false, Locale::En, json!({ "inPlay": {} }))
            .text
            .full,
        each_filled(&parts[..2], &[true, false], &[None, None])
    );
}

/// R5049000: an Upgrade moves a fused text's key on every part that declares it, each from its own printed
/// number by its own step, as the engine reads it (`params::tuned_value`).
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

/// R5049000: the view's number for a key is its first declaring part's, as the engine reads it; a later part that
/// declares the key prints its own.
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
    // The view's numbers are the face the card stands on: its Radiant face reads its own.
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

/// R5049000: a fusion of fusions fills each leaf, the inner one read from the id it spells (R179) where the
/// view carries only the outer definition (R243).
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

// ---- A unit holding gear (issue #5050) ---------------------------------------------------------------------

const RADI: &str = "stinkyscapeplus-060";
const REPEATER: &str = "stinkyscape-051";

/// Radi with Repeater mk3 equipped, then Beam mk3, as the Fuse builds it: each pick fused onto the unit again,
/// `[newest, (older + host)]`.
fn equipped_radi() -> jackioh_engine::wire::CardDef {
    let once = fused(1, &[&catalog_def(REPEATER), &catalog_def(RADI)]);
    fused(2, &[&catalog_def(BEAM), &once])
}

/// R5050000: a unit holding gear prints as a Starship does (R2249000): named for the card it was equipped into, its
/// rules box that card's own text, its numbers filled, then the gear, oldest first, each a card on the face it
/// reads on; on a Radiant unit every piece reads Radiant. One Weapon onto a Unit is gear as well.
#[test]
fn r5050000_a_unit_holding_gear_prints_its_host_and_lists_its_gear() {
    let radi = catalog_def(RADI);
    let def = equipped_radi();
    assert_eq!(
        def.name, "Beam mk3 + Repeater mk3 + Radi",
        "PREMISE: the engine joins the names"
    );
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
        assert!(gear.term.is_some(), "the Equip term heads the list");
    }
    let one = fused(3, &[&catalog_def(BEAM), &catalog_def("core-020")]);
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
    let one = fused(4, &[&catalog_def(BEAM), &catalog_def("core-020")]);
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

/// R5050000: only a unit holding gear: a Starship lists its own pieces (R2249000), gear fused onto gear has no
/// host, and a host that is itself two cards that are no gear prints as the Fuse joined it.
#[test]
fn r5050000_a_starship_gear_alone_and_two_hosts_list_no_gear() {
    let hull = catalog_def(HULL);
    let ship = fused(5, &[&hull, &catalog_def(BEAM)]);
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
    let hosts = fused(
        7,
        &[
            &catalog_def(BEAM),
            &catalog_def("core-011"),
            &catalog_def("core-020"),
        ],
    );
    let face = face_of_def(&hosts, false, Locale::En, json!({ "inPlay": {} }));
    assert!(face.equipped.is_none());
    assert_eq!(face.name, hosts.name);
}

/// R5482006: Jilliax Deluxe holding two Modules prints as a unit holding gear does: named for itself, the two
/// Modules listed under Equipped, on either face; and the Modules are the cards its catalog entry refers to.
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
    let def = fused(9, &[&catalog_def(DURABILITY), &catalog_def(PERFECT), &jilliax]);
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
        for in_chinese in [false, true] {
            assert!(
                glossary_for(&text, &[], &[], in_chinese).is_empty(),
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
        assert!(glossary_for(&[], &[kind], &[], false).is_empty(), "{kind:?}");
    }
    assert!(glossary_for(&[], &[], &["Buff".into(), "Nerf".into()], true).is_empty());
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
        for in_chinese in [false, true] {
            let entries = glossary_for(&text, &[], &[], in_chinese);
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

/// R5049000, R1301: a Chinese face fills its parts' Chinese templates with each part's own numbers, as the
/// English fills its own (#5556): a Smoothie holding Fluffruit and a Radiant Juicy Kumquat Melon prints
/// "+1/+1" and "减少(2)点", never `{stats}` or `{discount}`, as its gained text and on the fusion's own face.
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
