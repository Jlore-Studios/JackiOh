//! R1846000–R1846003: the card metrics over the real catalog. `crates/cards/build.rs` counts each
//! script's code lines and compiles in the BUSTED and complicated lists; they grow with the catalog, so
//! this file names no card it expects in them but holds each list to its threshold and the cards beside
//! it. The query's options on fixture cards are the engine's
//! (`crates/engine/tests/rules/card_metrics.rs`). Fixture sources at the end hold the scanners:
//! `without_comments`, the extra-turn list (R846) and the readers of the lists (R2173000) and of the
//! win rates of record (R3882000).

use std::collections::BTreeMap;

use jackioh_cards::code_lines::{
    card_code, code_lines, owes_extra_turn, reads_card_lists, reads_win_rate_record, rewrites_text,
    rolls_with_luck, without_comments,
};
use jackioh_cards::query::{CardQuery, query};
use jackioh_cards::{
    BUSTED, CATALOG, CODE_LINES, COMPLICATED, EXTRA_TURN_CARDS, LUCK_ROLLERS, TEXT_REWRITERS, card_lists_at,
    carried_versions, register_all, shipped_catalog, shipped_versions,
};
use jackioh_engine::catalog::set_is_open;
use jackioh_engine::{
    BUSTED_CODE_LINES, COMPLICATED_CODE_LINES, CardDef, Complexity, GLITCH_DEF_ID, SIMPLE_CODE_LINES,
    SINGLE_PLAYER_SETS, SetName, card_metrics, code_lines_of, complexity_of, complexity_of_lines, is_busted,
    is_complicated, is_extra_turn_card, is_simple, with_shipped,
};

fn ids_of_defs<'a>(defs: impl IntoIterator<Item = &'a CardDef>) -> Vec<String> {
    defs.into_iter().map(|def| def.id.clone()).collect()
}

fn sorted(mut ids: Vec<String>) -> Vec<String> {
    ids.sort();
    ids
}

fn recount(source: &str) -> usize {
    source
        .lines()
        .map(str::trim)
        .take_while(|line| !line.starts_with("#[cfg(test)]"))
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .count()
}

#[test]
fn r1846000_every_catalog_entry_has_its_scripts_code_lines_sorted_by_id() {
    register_all();
    let ids: Vec<&str> = CODE_LINES.iter().map(|(id, _)| *id).collect();
    let mut catalog: Vec<&str> = CATALOG.keys().map(String::as_str).collect();
    catalog.sort_unstable();
    assert_eq!(ids, catalog, "one count per catalog entry, a token's included, sorted by id");
    for (id, count) in CODE_LINES {
        assert!(*count > 0, "{id}: a script holds code");
        assert_eq!(code_lines_of(id), Some(*count), "{id}");
    }
    assert_eq!(
        card_metrics().code_lines,
        CODE_LINES,
        "register_all hands the compiled metrics to the engine"
    );
}

#[test]
fn r1846000_a_count_is_its_scripts_code_lines_above_its_tests() {
    register_all();
    // Two scripts with no block comment, read as text: Core #91 near the complicated threshold, Classic
    // #19 near the BUSTED one.
    for (id, source) in [
        ("core-091", include_str!("../../src/scripts/core/c091_fed_fauci.rs")),
        ("classic-019", include_str!("../../src/scripts/classic/c019_lizards_breath.rs")),
    ] {
        assert!(!source.contains("/*"), "{id}: no block comment");
        assert_eq!(code_lines_of(id), Some(recount(source)), "{id}");
    }
}

type List = (&'static str, &'static [&'static str], usize, fn(&str) -> bool);

#[test]
fn r1846000_each_list_is_every_card_over_its_threshold_with_a_card_on_each_side() {
    register_all();
    assert_eq!((BUSTED_CODE_LINES, COMPLICATED_CODE_LINES), (100, 60));
    let lists: [List; 2] = [
        ("BUSTED", BUSTED, BUSTED_CODE_LINES, is_busted),
        ("complicated", COMPLICATED, COMPLICATED_CODE_LINES, is_complicated),
    ];
    for (name, list, over, reads) in lists {
        let expected: Vec<&str> =
            CODE_LINES.iter().filter(|(_, count)| *count > over).map(|(id, _)| *id).collect();
        assert_eq!(list, expected.as_slice(), "{name}: the ids over {over}, by id");
        for (id, count) in CODE_LINES {
            assert_eq!(reads(id), *count > over, "{name}: {id} has {count} lines");
        }
        let (shortest_over, its_lines) = CODE_LINES
            .iter()
            .filter(|(_, count)| *count > over)
            .min_by_key(|(_, count)| *count)
            .expect("a card over the threshold");
        let (longest_not, not_lines) = CODE_LINES
            .iter()
            .filter(|(_, count)| *count <= over)
            .max_by_key(|(_, count)| *count)
            .expect("a card on or under the threshold");
        assert!(reads(shortest_over), "{name}: {shortest_over} has {its_lines} lines");
        assert!(!reads(longest_not), "{name}: {longest_not} has {not_lines} lines");
    }
    assert!(BUSTED.iter().all(|id| COMPLICATED.contains(id)), "a BUSTED card is complicated too");
}

#[test]
fn r1846000_the_query_draws_each_list_from_the_sets_that_ship() {
    register_all();
    let asks = [
        (CardQuery { busted: Some(true), ..CardQuery::default() }, BUSTED),
        (CardQuery { complicated: Some(true), ..CardQuery::default() }, COMPLICATED),
    ];
    for (ask, list) in asks {
        let listed = || list.iter().map(|id| &CATALOG[*id]).filter(|def| set_is_open(def.set));
        // §5.1: a token joins only a pool that takes tokens, and Glitch none (R674).
        assert_eq!(sorted(ids_of_defs(query(&ask))), sorted(ids_of_defs(listed().filter(|def| !def.token))));
        let with_tokens = CardQuery { with_tokens: Some(true), ..ask.clone() };
        assert_eq!(
            sorted(ids_of_defs(query(&with_tokens))),
            sorted(ids_of_defs(listed().filter(|def| def.id != GLITCH_DEF_ID)))
        );
        assert!(!query(&ask).is_empty(), "the pool holds cards");
    }
}

// R1846001, R4577000: Infinite Assault is the first single-player set to hold a card.
#[test]
fn r1846001_every_set_adds_the_open_single_player_sets_cards() {
    register_all();
    let single_player: Vec<&str> = CATALOG
        .values()
        .filter(|def| SINGLE_PLAYER_SETS.contains(&def.set))
        .map(|def| def.set.as_str())
        .collect();
    assert!(!single_player.is_empty());
    assert!(single_player.iter().all(|set| *set == "Infinite Assault"));
    let busted = CardQuery { busted: Some(true), ..CardQuery::default() };
    let every = CardQuery { every_set: Some(true), ..busted.clone() };
    let shipped = ids_of_defs(query(&busted));
    let added: Vec<String> =
        ids_of_defs(query(&every)).into_iter().filter(|id| !shipped.contains(id)).collect();
    assert!(!added.is_empty(), "everySet adds the Assault's BUSTED cards");
    assert!(added.iter().all(|id| id.starts_with("infiniteassault-")));
    assert!(shipped.iter().all(|id| ids_of_defs(query(&every)).contains(id)));
}

/// R8363000: no pool, deck or preview-less query deals a Puzzle Box card but one that names the set or the card.
#[test]
fn r8363000_only_a_pool_naming_the_puzzle_box_reaches_it() {
    register_all();
    let of_set = |ask: &CardQuery| {
        ids_of_defs(query(ask)).into_iter().filter(|id| id.starts_with("puzzlebox-")).count()
    };
    let every = CardQuery { every_set: Some(true), with_tokens: Some(true), ..CardQuery::default() };
    assert_eq!(of_set(&CardQuery::default()), 0);
    assert_eq!(of_set(&every), 0);
    let named: CardQuery =
        serde_json::from_value(serde_json::json!({ "set": "Puzzle Box" })).expect("a query");
    let held = CATALOG.values().filter(|def| def.set == SetName::PuzzleBox).count();
    assert!(held > 0);
    assert_eq!(of_set(&named), held);
    let one: CardQuery =
        serde_json::from_value(serde_json::json!({ "defId": ["puzzlebox-001"] })).expect("a query");
    assert_eq!(of_set(&one), 1);
    let puzzle_box = CATALOG.values().filter(|def| def.set == SetName::PuzzleBox);
    assert!(puzzle_box.clone().all(|def| !jackioh_engine::catalog::deckable(def)), "no deck may hold one");
}

/// R9249052: nor a Battlegrounds card.
#[test]
fn r9249052_only_a_pool_naming_battlegrounds_reaches_it() {
    register_all();
    let of_set = |ask: &CardQuery| {
        ids_of_defs(query(ask)).into_iter().filter(|id| id.starts_with("battlegrounds-")).count()
    };
    let every = CardQuery { every_set: Some(true), with_tokens: Some(true), ..CardQuery::default() };
    assert_eq!(of_set(&CardQuery::default()), 0);
    assert_eq!(of_set(&every), 0);
    let named: CardQuery =
        serde_json::from_value(serde_json::json!({ "set": "Battlegrounds", "withTokens": true }))
            .expect("a query");
    let set = CATALOG.values().filter(|def| def.set == SetName::Battlegrounds);
    assert!(set.clone().count() > 0);
    assert_eq!(of_set(&named), set.clone().count());
    let one: CardQuery =
        serde_json::from_value(serde_json::json!({ "defId": ["battlegrounds-001"] })).expect("a query");
    assert_eq!(of_set(&one), 1);
    assert!(set.clone().all(|def| !jackioh_engine::catalog::deckable(def)), "no deck may hold one");
}

/// R9249053: a rewrite's `lookOf` names a card of another set, of its name, type, rarity and flavor, that wears its own look.
#[test]
fn r9249053_a_battlegrounds_rewrite_wears_the_card_it_shares_its_name_with() {
    let rewrites: Vec<&CardDef> = CATALOG.values().filter(|def| def.look_of.is_some()).collect();
    assert!(!rewrites.is_empty());
    for def in rewrites {
        let original = def.look_of.as_deref().and_then(|id| CATALOG.get(id));
        let original = original.unwrap_or_else(|| panic!("{}: lookOf names no card", def.id));
        assert_eq!(def.set, SetName::Battlegrounds, "{}", def.id);
        assert_ne!(original.set, SetName::Battlegrounds, "{}", def.id);
        assert_eq!(original.look_of, None, "{}: {} wears another's look", def.id, original.id);
        let looks =
            |card: &CardDef| (card.name.clone(), card.type_, card.rarity, card.printed_rarity, card.flavor);
        assert_eq!(looks(def), looks(original), "{}: name, type, rarity and flavor", def.id);
    }
}

#[test]
fn r1846003_r2173000_a_fold_under_a_carried_version_reads_its_own_lists_or_the_builds() {
    register_all();
    let build = card_metrics();
    let versions = carried_versions();
    assert!(!versions.is_empty(), "the build carries older versions");
    for version in versions {
        let shipped = shipped_catalog(version).expect("a carried version's catalog");
        // R2173000: a version that kept its own lists folds against them; one that kept none (from before the
        // first card reading them) against the build's.
        let expected = match shipped.card_lists() {
            None => build,
            Some(lists) => jackioh_engine::CardMetrics {
                code_lines: build.code_lines,
                busted: &lists.busted,
                complicated: &lists.complicated,
                extra_turn_cards: build.extra_turn_cards,
            },
        };
        assert_eq!(
            with_shipped(Some(shipped), card_metrics),
            expected,
            "{version}: its own lists, else the build's"
        );
    }
}

/// R5558000: v0.7.0 is the first to hold FvH #114; a version before it reads the build's count.
/// `card_lists_at`, which a past id reads its level off, is each version's own lists, unbuilt.
#[test]
fn r5558000_every_version_from_v0_7_0_keeps_a_simple_list_its_folds_read() {
    register_all();
    let order = shipped_versions();
    let from = order.iter().position(|version| *version == "v0.7.0").expect("v0.7.0 shipped");
    let mut from_on = 0;
    for version in carried_versions() {
        let shipped = shipped_catalog(version).expect("a carried version's catalog");
        assert_eq!(card_lists_at(version), shipped.card_lists(), "{version}");
        let at = order.iter().position(|listed| *listed == version).expect("in order");
        let simple = shipped.card_lists().and_then(|lists| lists.simple.as_ref());
        if at < from {
            assert!(simple.is_none(), "{version}: no simple list before v0.7.0");
            continue;
        }
        from_on += 1;
        let simple = simple.unwrap_or_else(|| panic!("{version}: its simple list"));
        assert!(shipped.defs().contains_key("felinorsvshumans-114"), "{version}");
        with_shipped(Some(shipped), || {
            for id in shipped.defs().keys() {
                assert_eq!(is_simple(id), simple.binary_search(&id.as_str()).is_ok(), "{version}: {id}");
            }
        });
        let complicated = &shipped.card_lists().expect("its lists").complicated;
        for id in simple {
            assert!(CATALOG.contains_key(*id), "{version}: {id}");
            assert!(!complicated.contains(id), "{version}: {id}");
        }
        assert!(simple.windows(2).all(|pair| pair[0] < pair[1]), "{version}: sorted");
    }
    // The rule the lists were counted by.
    assert_eq!(SIMPLE_CODE_LINES, 10);
    assert!(from_on > 0, "the build carries a version from v0.7.0");
}

/// R5558000: `busted` is the Busted level and `complicated` the Complicated and Busted ones; outside a
/// fold each level is its count's.
#[test]
fn r5558000_the_aliases_answer_each_versions_kept_lists_exactly() {
    register_all();
    for (id, lines) in CODE_LINES {
        assert_eq!(is_busted(id), BUSTED.contains(id), "{id}");
        assert_eq!(is_complicated(id), COMPLICATED.contains(id), "{id}");
        assert_eq!(complexity_of(id), Some(complexity_of_lines(*lines)), "{id}");
    }
    for version in carried_versions() {
        let shipped = shipped_catalog(version).expect("a carried version's catalog");
        let Some(lists) = shipped.card_lists() else {
            continue;
        };
        with_shipped(Some(shipped), || {
            for id in shipped.defs().keys() {
                let id = id.as_str();
                assert_eq!(is_busted(id), lists.busted.contains(&id), "{version}: {id}");
                assert_eq!(is_complicated(id), lists.complicated.contains(&id), "{version}: {id}");
                if !lists.complicated.contains(&id) {
                    assert!(
                        complexity_of(id).is_some_and(|level| level <= Complexity::Involved),
                        "{version}: {id}"
                    );
                }
            }
        });
    }
}

/// R5558000: a query's `complexity` (JSON or a Rust field), `complexity_of` or `is_simple` is a read; a
/// mention in a comment or the tests is not.
#[test]
fn r5558000_a_script_reads_the_levels_once_its_code_spells_one() {
    for read in [
        r#"json!({ "complexity": "Busted" })"#,
        "CatalogQueryArgs { complexity: None, ..Default::default() }",
        r#"complexity_of("x")"#,
        r#"is_simple("x")"#,
    ] {
        let source = format!(
            "pub fn script() -> CardScripts {{\n    let _ = {read};\n    CardScripts::default()\n}}\n"
        );
        assert!(reads_card_lists(&source), "{read}");
        let commented = format!(
            "// {read}\npub fn script() -> CardScripts {{\n    CardScripts::default()\n}}\n#[cfg(test)]\nmod tests {{\n    fn reads() {{ let _ = {read}; }}\n}}\n"
        );
        assert!(!reads_card_lists(&commented), "{read} in a comment and its tests");
    }
}

/// R5560000: code naming `simplest` reads the levels unless the line sets it off (M+ #2 NA Tech's); a
/// mention in a comment or its tests is no read.
#[test]
fn r5560000_a_script_reads_the_levels_once_a_random_fuse_names_simplest() {
    for read in [
        r#"json!({ "simplest": true })"#,
        r#"json!({ "simplest": simplest })"#,
        "simplest_smoothie(3, false)",
    ] {
        let source = format!(
            "pub fn script() -> CardScripts {{\n    let _ = {read};\n    CardScripts::default()\n}}\n"
        );
        assert!(reads_card_lists(&source), "{read}");
        let commented = format!(
            "// {read}\npub fn script() -> CardScripts {{\n    CardScripts::default()\n}}\n#[cfg(test)]\nmod tests {{\n    fn reads() {{ let _ = {read}; }}\n}}\n"
        );
        assert!(!reads_card_lists(&commented), "{read} in a comment and its tests");
    }
    let off = "pub fn script() -> CardScripts {\n    let _ = json!({\n        \"simplest\": false,\n    });\n    CardScripts::default()\n}\n";
    assert!(!reads_card_lists(off), "a fuse that sets it off reads nothing");
}

/// R846: M #19.1's and S #4.3's cries and S #4.4's Trap step are listed, not S #4.1 Farewell, a
/// Terminus Spell beside them.
#[test]
fn r846_the_build_lists_the_scripts_that_owe_an_extra_turn_sorted_by_id() {
    register_all();
    let mut sorted = EXTRA_TURN_CARDS.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(EXTRA_TURN_CARDS, sorted.as_slice(), "sorted by id, each once");
    for id in EXTRA_TURN_CARDS {
        assert!(CATALOG.contains_key(*id), "{id}: a catalog card");
    }
    assert_eq!(
        card_metrics().extra_turn_cards,
        EXTRA_TURN_CARDS,
        "register_all hands the extra-turn cards to the engine"
    );
    for (id, source) in [
        ("meditative-019-1", include_str!("../../src/scripts/meditative/c019_1_temporal_rift.rs")),
        ("stinkyscape-004-3", include_str!("../../src/scripts/stinkyscape/c004_3_event_horizon.rs")),
        ("stinkyscape-004-4", include_str!("../../src/scripts/stinkyscape/c004_4_last_word.rs")),
    ] {
        assert!(owes_extra_turn(source), "{id}: its script owes an extra turn");
        assert!(is_extra_turn_card(id), "{id}: the engine lists it");
    }
    assert!(!owes_extra_turn(include_str!("../../src/scripts/stinkyscape/c004_1_farewell.rs")));
    assert!(!is_extra_turn_card("stinkyscape-004-1"));
}

/// R846: whichever hook returns it, a Unit's cry or a Trap's resumed reveal, so a card added later is
/// priced with no list to join.
#[test]
fn r846_a_fixture_script_owes_an_extra_turn_once_its_code_names_take_extra_turn_in_any_hook() {
    let cry = r#"
pub const ID: &str = "fixture-unit";
use jackioh_engine::prelude::*;
pub fn script() -> CardScripts {
    CardScripts {
        cry: Some(hook(|_ctx| vec![take_extra_turn(json_as(json!({})))])),
        ..CardScripts::default()
    }
}
"#;
    assert!(owes_extra_turn(cry), "a Unit's cry");
    let trap = r#"
pub const ID: &str = "fixture-trap";
use jackioh_engine::effects::{end_turn, take_extra_turn};
use jackioh_engine::prelude::*;
fn after_prevent(ctx: &EffectContext) -> Vec<Effect> {
    vec![end_turn(json_as(json!({}))), take_extra_turn(json_as(json!({})))]
}
"#;
    assert!(owes_extra_turn(trap), "a Trap's resumed reveal step");
    let comments = r#"
//! Owes nothing: `take_extra_turn` is named in its comments only.
pub const ID: &str = "fixture-comment";
/* take_extra_turn(json_as(json!({}))) */
pub fn script() -> CardScripts {
    CardScripts::default() // take_extra_turn
}
"#;
    assert!(!owes_extra_turn(comments), "named in comments only");
    let tests = r#"
pub const ID: &str = "fixture-tested";
pub fn script() -> CardScripts {
    CardScripts::default()
}
#[cfg(test)]
mod tests {
    use jackioh_engine::effects::take_extra_turn;
}
"#;
    assert!(!owes_extra_turn(tests), "named in its tests only");
    let longer = r#"
pub const ID: &str = "fixture-longer";
pub fn script() -> CardScripts {
    let _ = (take_extra_turns(), not_take_extra_turn());
    CardScripts::default()
}
"#;
    assert!(!owes_extra_turn(longer), "only inside longer names");
}

/// R1846000: nested and multi-line `/* */` blocks go too; a lone slash, a string (escaped or raw) or a
/// character literal stays code.
#[test]
fn r1846000_a_comment_goes_and_a_string_or_character_literal_stays_code() {
    let cases: &[(&str, &[&str])] = &[
        ("let x = a / b; // half", &["let x = a / b; "]),
        ("let x = 2 /* two */ * 3;", &["let x = 2  * 3;"]),
        // A star or a slash inside a block does not end it; a nested block ends at its own close.
        ("/* 2 * 3 / 4 */ x", &[" x"]),
        ("/* a /* b */ c */ d", &[" d"]),
        ("/* /**/ */ x", &[" x"]),
        ("/* a\n /* b */\n c */ d", &["", "", " d"]),
        // A `//` inside a string is code, and an escaped quote does not end the string.
        (r#"let s = "a // b";"#, &[r#"let s = "a // b";"#]),
        (r#"let s = "a\" // b"; // c"#, &[r#"let s = "a\" // b"; "#]),
        // A raw string ends at its own quote and hashes, and a backslash in it escapes nothing.
        (r#"let s = r"a\"; // c"#, &[r#"let s = r"a\"; "#]),
        (r#"let b = br"a\"; // c"#, &[r#"let b = br"a\"; "#]),
        // A name run into a quote opens a plain string, not a raw one: classify reads TypeScript here
        // (R2050000).
        (r#"x = bar"a\" // b"; // c"#, &[r#"x = bar"a\" // b"; "#]),
        (r##"let s = r#"a\"#; // c"##, &[r##"let s = r#"a\"#; "##]),
        (r##"let s = r#"say "hi" // x"#; // c"##, &[r##"let s = r#"say "hi" // x"#; "##]),
        // It runs on over lines, and a quote ending a line closes none with hashes.
        ("let s = r#\"a \"b\"\n// c\n\"#; // d", &["let s = r#\"a \"b\"", "// c", "\"#; "]),
        // A character literal's quote opens no string, and an escaped one closes after its escaped
        // character, a quote among them.
        ("let c = '\"'; // c", &["let c = '\"'; "]),
        (r#"let q = ['a','\n','"']; // c"#, &[r#"let q = ['a','\n','"']; "#]),
        (r#"let q = ['\'','"']; // c"#, &[r#"let q = ['\'','"']; "#]),
        (r#"let q = [' ','\x41','"']; // c"#, &[r#"let q = [' ','\x41','"']; "#]),
    ];
    for (source, lines) in cases {
        assert_eq!(without_comments(source), lines.to_vec(), "{source}");
    }
}

/// R2173000 (the BUSTED and complicated lists), R3882000 (the win rates of record): a reader spelled
/// above the tests and outside comments.
#[test]
fn r2173000_r3882000_a_script_reads_the_lists_or_the_record_once_its_code_spells_a_reader() {
    let lists = r#"
pub fn script() -> CardScripts {
    let _ = is_busted("x");
    CardScripts::default()
}
"#;
    let record = r#"
pub fn script() -> CardScripts {
    let _ = tier_of_record("x");
    CardScripts::default()
}
"#;
    let neither = r#"
// is_busted("x"), tier_of_record("x")
pub fn script() -> CardScripts {
    CardScripts::default()
}
#[cfg(test)]
mod tests {
    fn reads() {
        let _ = (is_busted("x"), tier_of_record("x"));
    }
}
"#;
    assert!(reads_card_lists(lists), "a script spelling is_busted reads the lists");
    assert!(!reads_win_rate_record(lists), "and not the record");
    assert!(reads_win_rate_record(record), "a script spelling tier_of_record reads the record");
    assert!(!reads_card_lists(record), "and not the lists");
    assert!(!reads_card_lists(neither), "named in a comment and its tests only");
    assert!(!reads_win_rate_record(neither), "named in a comment and its tests only");
}

/// R4609000: a verb Immutable stops; a `"vanilla": true` field (a Vanilla copy's), the verb's `use`, a
/// comment or a test's call is none.
#[test]
fn rewrites_text_reads_a_rewriting_call_above_the_tests_and_outside_comments() {
    let calls = r#"
pub const ID: &str = "fixture-unit";
use jackioh_engine::prelude::*;
pub fn script() -> CardScripts {
    CardScripts {
        cry: Some(hook(|_ctx| vec![degrade (json_as(json!({ "target": "enemy" })))])),
        ..CardScripts::default()
    }
}
"#;
    assert!(rewrites_text(calls), "a call, spaced or not");
    for verb in ["transform_random", "vanilla", "fuse_cards", "equip_picks"] {
        let source = format!("pub fn script() -> CardScripts {{ hook(|_ctx| vec![{verb}(args)]) }}");
        assert!(rewrites_text(&source), "{verb}");
    }
    let field = r#"
use jackioh_engine::effects::{summon_copy, vanilla};
pub fn script() -> CardScripts {
    // vanilla(Default::default())
    /* degrade(json_as(json!({}))) */
    hook(|_ctx| vec![summon_copy(json_as(json!({ "vanilla": true, "from": "enemy" })))])
}
pub fn devanilla(x: i32) -> i32 { x }
#[cfg(test)]
mod tests {
    fn plays() { vanilla(Default::default()); }
}
"#;
    assert!(!rewrites_text(field), "a field, a use, a comment, a longer name and a test's call");
}

/// R4609000: Core #83's Transform and Meditative #24's and C+ #9's Vanilla, not Core #8 or Core #61,
/// whose Vanilla copy is a field.
#[test]
fn text_rewriters_lists_the_scripts_that_call_a_rewriting_verb_sorted_by_id() {
    let mut sorted = TEXT_REWRITERS.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(TEXT_REWRITERS, sorted.as_slice(), "sorted by id, each once");
    for id in TEXT_REWRITERS {
        assert!(CATALOG.contains_key(*id), "{id}: a catalog card");
    }
    for (id, source) in [
        ("core-083", include_str!("../../src/scripts/core/c083_transmogulate.rs")),
        ("meditative-024", include_str!("../../src/scripts/meditative/c024_polymorph.rs")),
        ("classicplus-009", include_str!("../../src/scripts/classic_plus/c009_silence.rs")),
    ] {
        assert!(rewrites_text(source), "{id}: its script rewrites a card's text");
        assert!(TEXT_REWRITERS.contains(&id), "{id}: the build lists it");
    }
    for (id, source) in [
        ("core-008", include_str!("../../src/scripts/core/c008_mr_vanilla.rs")),
        ("core-061", include_str!("../../src/scripts/core/c061_prejudiced_postdoc.rs")),
    ] {
        assert!(!rewrites_text(source), "{id}: its script calls no rewriting verb");
        assert!(!TEXT_REWRITERS.contains(&id), "{id}: the build leaves it out");
    }
}

/// R8784000: a series card's code is its file's constants, then its series' body; a flag reads its own file's
/// calls too. A card of no series is its own code, and one that names a missing series, two, or none in
/// particular is refused.
#[test]
fn r8784000_a_series_cards_code_is_its_constants_and_its_series_body() {
    let card = r#"
//! A fixture.
use crate::scripts::series::rays;
use jackioh_engine::prelude::*;

pub const ID: &str = "fixture-001";

/// Its uses.
const USES: i32 = 1;

pub fn script() -> CardScripts {
    rays::script(USES)
}

#[cfg(test)]
mod tests {
    const SEEDS: usize = 8;
    fn owes() { take_extra_turn(json_as(json!({}))); }
}
"#;
    let body = r#"
//! The rays.
use jackioh_engine::prelude::*;

fn ray(uses: i32) -> Script {
    CALL
}

pub fn script(uses: i32) -> CardScripts {
    let base = ray(uses);
    CardScripts { radiant: base.clone(), base }
}
"#;
    let series = |call: &str| BTreeMap::from([("rays".to_string(), body.replace("CALL", call))]);
    let plain = card_code(card, &series("Script::default()")).expect("a series card");
    let read: Vec<String> = jackioh_cards::code_lines::script_code(&plain.body).collect();
    assert_eq!(
        read[..4],
        [
            "pub const ID: &str = \"fixture-001\";",
            "const USES: i32 = 1;",
            "use jackioh_engine::prelude::*;",
            "fn ray(uses: i32) -> Script {",
        ]
    );
    // Two constants, the body's `use`, `ray`'s three lines and `script`'s four.
    assert_eq!(code_lines(&plain.body), 10);

    type Flag = (&'static str, fn(&str) -> bool);
    let flags: [Flag; 5] = [
        ("is_busted(\"x\")", reads_card_lists),
        ("tier_of_record(\"x\")", reads_win_rate_record),
        ("take_extra_turn(args)", owes_extra_turn),
        ("degrade(args)", rewrites_text),
        ("flip_coin(args)", rolls_with_luck),
    ];
    for (call, flag) in flags {
        assert!(!flag(&plain.flagged), "{call}: spelled nowhere but the tests");
        let shared = card_code(card, &series(call)).expect("a series card");
        assert!(flag(&shared.flagged), "{call}: in the series' body");
        let own = card.replace("rays::script(USES)", &format!("{call};\n    rays::script(USES)"));
        let own = card_code(&own, &series("Script::default()")).expect("a series card");
        assert!(flag(&own.flagged), "{call}: left in the card's own file");
    }

    let alone = card.replace("use crate::scripts::series::rays;", "");
    let alone_code = card_code(&alone, &BTreeMap::new()).expect("a card of no series");
    assert_eq!((alone_code.body.as_str(), alone_code.flagged.as_str()), (alone.as_str(), alone.as_str()));

    assert!(card_code(card, &BTreeMap::new()).is_err(), "a series with no file");
    for named in ["series::rays;\nuse crate::scripts::series::beam;", "series::{rays, beam};"] {
        let two = card.replace("series::rays;", named);
        assert!(card_code(&two, &series("Script::default()")).is_err(), "{named}");
    }
}

/// R8784000: the series' cards count as they did when each held its own body (R1846000), so each keeps its
/// level and its flags.
#[test]
fn r8784000_the_cards_of_a_series_keep_their_level_and_flags() {
    register_all();
    let levels: [(&[&str], Complexity); 6] = [
        (&["stinkyscape-050", "stinkyscape-054", "stinkyscape-058"], Complexity::Busted),
        (&["stinkyscape-052", "stinkyscape-056", "stinkyscape-060"], Complexity::Complicated),
        (&["stinkyscapeplusplus-002", "stinkyscapeplusplus-003"], Complexity::Involved),
        (&["stinkyscapeplus-143", "stinkyscapeplus-144"], Complexity::Standard),
        (&["stinkyscapeplus-146", "stinkyscapeplus-147", "stinkyscapeplus-148"], Complexity::Standard),
        (
            &[
                "vainglorious-155",
                "vainglorious-156",
                "vainglorious-157",
                "vainglorious-158",
                "vainglorious-159",
            ],
            Complexity::Simple,
        ),
    ];
    for (ids, level) in levels {
        for id in ids {
            assert_eq!(complexity_of(id), Some(level), "{id}: {:?} lines", code_lines_of(id));
        }
    }
    for id in [
        "stinkyscape-064",
        "stinkyscape-065",
        "stinkyscape-066",
        "stinkyscapeplusplus-017",
        "stinkyscapeplusplus-018",
    ] {
        assert!(LUCK_ROLLERS.contains(&id), "{id}: its series' body rolls with luck");
    }
}
