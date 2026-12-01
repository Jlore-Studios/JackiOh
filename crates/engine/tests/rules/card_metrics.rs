//! R1846000 and R1846001 (issue #1846, Stinkyscape's card metrics): the BUSTED and complicated pools, which
//! `crates/cards/build.rs` compiles in from every script's code lines; `everySet` (Stinkyscape #109's).
//! R5558000: the complexity levels those code lines make, the `complexity` filter and its two aliases.
//! Fixtures only (CLAUDE.md: the engine does not depend on crates/cards); the real lists are proved in
//! `crates/cards/tests/cross/card_metrics.rs`.

use jackioh_engine::testkit::*;

fn face() -> Value {
    json!({ "keywords": [], "text": "fixture" })
}

fn card(id: &str, set: &str, index: &str, token: bool) -> CardDef {
    json_as(json!({
        "id": id,
        "index": index,
        "name": format!("Metrics fixture {id}"),
        "set": set,
        "type": "Spell",
        "tags": if token { vec!["Token"] } else { vec![] },
        "rarity": if token { "Token" } else { "Common" },
        "token": token,
        "cost": 1,
        "base": face(),
        "radiant": face(),
    }))
}

/// Core cards on each side of both thresholds, a long Core token, a long card of each single-player
/// set and one of the held single-player set (R4577000).
fn defs() -> CardDefs {
    [
        card("core-001", "Core", "1", false),
        card("core-002", "Core", "2", false),
        card("core-003", "Core", "3", false),
        card("core-004", "Core", "4", false),
        card("core-005", "Core", "5", false),
        card("core-005-1", "Core", "5.1", true),
        card("boss-001", "Boss", "1", false),
        card("bossx-001", "Boss-X", "1", false),
        card("infiniteassault-001", "Infinite Assault", "1", false),
    ]
    .into_iter()
    .map(|def| (def.id.clone(), def))
    .collect()
}

fn code_lines() -> Vec<(&'static str, usize)> {
    vec![
        ("core-001", BUSTED_CODE_LINES + 1),
        ("core-002", BUSTED_CODE_LINES),
        ("core-003", COMPLICATED_CODE_LINES + 1),
        ("core-004", COMPLICATED_CODE_LINES),
        ("core-005", 3),
        ("core-005-1", BUSTED_CODE_LINES * 2),
        ("boss-001", BUSTED_CODE_LINES * 2),
        ("bossx-001", BUSTED_CODE_LINES * 2),
        ("infiniteassault-001", BUSTED_CODE_LINES * 2),
    ]
}

fn setup() {
    register_catalog(defs());
    register_code_lines(code_lines());
}

fn pool(args: Value) -> Vec<String> {
    query(&json_as::<CatalogQueryArgs>(args))
        .into_iter()
        .map(|def| def.id.clone())
        .collect()
}

#[test]
fn r1846000_the_thresholds_are_the_designers_numbers() {
    // "Over 100 lines" is BUSTED and "over 60 lines" complicated: a card on the number is neither.
    assert_eq!(BUSTED_CODE_LINES, 100);
    assert_eq!(COMPLICATED_CODE_LINES, 60);
}

#[test]
fn r1846000_a_card_over_a_threshold_is_in_its_list_and_one_on_it_is_not() {
    setup();
    assert!(is_busted("core-001"));
    assert!(!is_busted("core-002"), "on the threshold is not over it");
    assert!(
        is_complicated("core-002"),
        "a card past 60 lines is complicated, BUSTED or not"
    );
    assert!(is_complicated("core-003"));
    assert!(!is_complicated("core-004"), "on the threshold is not over it");
    assert!(!is_busted("core-005") && !is_complicated("core-005"));
    assert_eq!(code_lines_of("core-003"), Some(COMPLICATED_CODE_LINES + 1));
    // A definition the metrics do not list (a fused or crafted one, a fixture) has no count.
    assert_eq!(code_lines_of("t-1:core-001+core-002"), None);
    assert!(!is_busted("t-1:core-001+core-002"));
    clear_overrides();
}

#[test]
fn r1846000_the_query_draws_the_busted_and_complicated_pools_from_the_sets_that_ship() {
    setup();
    // A pool that names no set draws from the sets that ship (R380, R1420), so the single-player sets
    // are out, and a token only joins a pool that takes tokens (§5.1).
    assert_eq!(pool(json!({ "busted": true })), vec!["core-001"]);
    assert_eq!(
        pool(json!({ "busted": true, "withTokens": true })),
        vec!["core-001", "core-005-1"]
    );
    assert_eq!(
        pool(json!({ "complicated": true })),
        vec!["core-001", "core-002", "core-003"]
    );
    // `false` forbids them, as `embiggen` and `tribute` do.
    assert_eq!(
        pool(json!({ "busted": false })),
        vec!["core-002", "core-003", "core-004", "core-005"]
    );
    assert_eq!(
        pool(json!({ "complicated": false })),
        vec!["core-004", "core-005"]
    );
    // Unasked, they filter nothing.
    assert_eq!(pool(json!({})).len(), 5);
    // A pool that names a set keeps to it, shipped or not.
    assert_eq!(pool(json!({ "busted": true, "set": "Boss" })), vec!["boss-001"]);
    clear_overrides();
}

#[test]
fn r1846001_every_set_adds_the_single_player_sets() {
    setup();
    assert_eq!(
        SINGLE_PLAYER_SETS,
        [SetName::Boss, SetName::BossX, SetName::InfiniteAssault]
    );
    assert!(SINGLE_PLAYER_SETS.iter().all(|set| !set_ships(*set)));
    // "Every BUSTED card the catalog holds, the single-player sets' included": the sets that ship,
    // then Boss and Boss-X, in `query`'s order.
    assert_eq!(
        pool(json!({ "busted": true, "everySet": true })),
        vec!["core-001", "boss-001", "bossx-001", "infiniteassault-001"]
    );
    assert_eq!(
        pool(json!({ "everySet": true })),
        vec![
            "core-001",
            "core-002",
            "core-003",
            "core-004",
            "core-005",
            "boss-001",
            "bossx-001",
            "infiniteassault-001"
        ]
    );
    // `false` is the default: the sets that ship.
    assert_eq!(
        pool(json!({ "busted": true, "everySet": false })),
        pool(json!({ "busted": true }))
    );
    // A pool that names its set or its cards keeps to them.
    assert_eq!(
        pool(json!({ "busted": true, "everySet": true, "set": "Core" })),
        vec!["core-001"]
    );
    assert_eq!(
        pool(json!({ "everySet": true, "defId": ["boss-001"] })),
        vec!["boss-001"]
    );
    // Tokens keep §5.1's rule.
    assert_eq!(
        pool(json!({ "busted": true, "everySet": true, "withTokens": true })),
        vec![
            "core-001",
            "core-005-1",
            "boss-001",
            "bossx-001",
            "infiniteassault-001"
        ]
    );
    // A set a thread previews is open, so it joins without `everySet` (R1420).
    let _preview = preview_sets(&[SetName::Boss]);
    assert_eq!(pool(json!({ "busted": true })), vec!["core-001", "boss-001"]);
    clear_overrides();
}

/// R4577000: the release turns the Infinite Assault's row to `SinglePlayer` (#4597), so no set is held
/// for single-player and its cards join the `everySet` pools, while a pool that names no set keeps to
/// the sets that ship and one that names the set or its cards keeps to them.
#[test]
fn r4577000_a_released_single_player_set_joins_every_set_pool() {
    setup();
    assert!(HELD_SINGLE_PLAYER_SETS.is_empty());
    assert!(!pool(json!({})).contains(&"infiniteassault-001".to_string()));
    assert!(pool(json!({ "everySet": true })).contains(&"infiniteassault-001".to_string()));
    assert_eq!(
        pool(json!({ "busted": true, "set": "Infinite Assault" })),
        vec!["infiniteassault-001"]
    );
    assert_eq!(
        pool(json!({ "defId": ["infiniteassault-001"] })),
        vec!["infiniteassault-001"]
    );
    assert_eq!(pool(json!({ "busted": true })), vec!["core-001"]);
    clear_overrides();
}

/// R2173000: a fold under a shipped version that kept its own lists reads them, not the build's, and
/// a fold under one that kept none reads the build's (here the testkit's), as the build itself does.
mod r2173000_a_fold_reads_its_versions_own_lists {
    use super::*;

    #[test]
    fn r2173000_a_version_with_lists_reads_them_and_one_without_the_builds() {
        setup();
        // The version shipped with core-005 BUSTED and core-004 complicated: the build counts them short.
        let kept = CardLists {
            busted: vec!["core-005"],
            complicated: vec!["core-005", "core-004"],
            ..CardLists::default()
        };
        register_shipped(vec![
            ShippedCatalog::new("v-lists", defs(), IndexMap::new()).with_card_lists(kept),
            ShippedCatalog::new("v-none", defs(), IndexMap::new()),
        ]);
        let with_lists = shipped_catalog("v-lists").expect("registered");
        let without = shipped_catalog("v-none").expect("registered");

        with_shipped(Some(with_lists), || {
            assert_eq!(pool(json!({ "busted": true })), vec!["core-005"]);
            assert_eq!(pool(json!({ "complicated": true })), vec!["core-004", "core-005"]);
            assert!(is_busted("core-005") && !is_busted("core-001"));
            assert!(is_complicated("core-004") && !is_complicated("core-003"));
            // The code lines stay the build's: no card reads a count.
            assert_eq!(code_lines_of("core-001"), Some(BUSTED_CODE_LINES + 1));
            assert_eq!(card_metrics().busted, ["core-005"]);
        });
        let build = card_metrics();
        assert_eq!(with_shipped(Some(without), card_metrics), build);
        with_shipped(Some(without), || {
            assert_eq!(pool(json!({ "busted": true })), vec!["core-001"]);
        });
        assert_eq!(pool(json!({ "busted": true })), vec!["core-001"]);
        clear_overrides();
    }
}

/// R5558000: the complexity levels by code lines (Simple to 20, Standard to 40, Involved to 60,
/// Complicated to 100, Busted over it), the `complexity` filter, `busted` and `complicated` as its
/// aliases, a past id's level and a fold's level and simple lists.
mod r5558000_complexity_levels {
    use super::*;

    /// Core cards on each side of every bound, named by their code lines, and one the metrics do not list.
    const BOUNDS: [usize; 8] = [20, 21, 40, 41, 60, 61, 100, 101];

    fn id(lines: usize) -> String {
        format!("core-{lines:03}")
    }

    fn level_defs() -> CardDefs {
        BOUNDS
            .iter()
            .map(|lines| card(&id(*lines), "Core", &lines.to_string(), false))
            .chain([card("core-999", "Core", "999", false)])
            .map(|def| (def.id.clone(), def))
            .collect()
    }

    fn levels_setup() {
        register_catalog(level_defs());
        let ids: Vec<(String, usize)> = BOUNDS.iter().map(|lines| (id(*lines), *lines)).collect();
        register_code_lines(ids.iter().map(|(id, lines)| (id.as_str(), *lines)).collect());
    }

    fn ids_at(lines: &[usize]) -> Vec<String> {
        lines.iter().map(|lines| id(*lines)).collect()
    }

    #[test]
    fn r5558000_each_boundary_is_on_its_level() {
        levels_setup();
        assert_eq!((SIMPLE_LEVEL_CODE_LINES, STANDARD_LEVEL_CODE_LINES), (20, 40));
        assert_eq!(
            Complexity::ALL,
            [
                Complexity::Simple,
                Complexity::Standard,
                Complexity::Involved,
                Complexity::Complicated,
                Complexity::Busted
            ]
        );
        assert!(Complexity::Simple < Complexity::Standard && Complexity::Complicated < Complexity::Busted);
        let expected = [
            (20, Complexity::Simple),
            (21, Complexity::Standard),
            (40, Complexity::Standard),
            (41, Complexity::Involved),
            (60, Complexity::Involved),
            (61, Complexity::Complicated),
            (100, Complexity::Complicated),
            (101, Complexity::Busted),
        ];
        for (lines, level) in expected {
            assert_eq!(complexity_of(&id(lines)), Some(level), "{lines} code lines");
            assert_eq!(complexity_of_lines(lines), level, "{lines} code lines");
        }
        assert_eq!(complexity_of_lines(0), Complexity::Simple);
        assert_eq!(complexity_of("core-999"), None, "the metrics do not list it");
        clear_overrides();
    }

    #[test]
    fn r5558000_the_filter_draws_exactly_its_levels() {
        levels_setup();
        assert_eq!(pool(json!({ "complexity": "Standard" })), ids_at(&[21, 40]));
        assert_eq!(
            pool(json!({ "complexity": ["Simple", "Busted"] })),
            ids_at(&[20, 101])
        );
        assert_eq!(pool(json!({ "complexity": ["Involved"] })), ids_at(&[41, 60]));
        assert_eq!(
            pool(json!({ "complexity": ["Simple", "Standard", "Involved", "Complicated", "Busted"] })),
            ids_at(&BOUNDS),
            "a card with no level is in no level's pool"
        );
        assert_eq!(pool(json!({})).len(), BOUNDS.len() + 1);
        // An empty list asks for nothing, as `tier`'s does.
        assert_eq!(pool(json!({ "complexity": [] })).len(), BOUNDS.len() + 1);
        clear_overrides();
    }

    #[test]
    fn r5558000_busted_and_complicated_draw_the_pools_they_drew() {
        setup();
        // `r1846000_the_query_draws_the_busted_and_complicated_pools_from_the_sets_that_ship`'s pools.
        let pools = [
            (
                json!({ "busted": true }),
                json!({ "complexity": "Busted" }),
                vec!["core-001"],
            ),
            (
                json!({ "busted": true, "withTokens": true }),
                json!({ "complexity": "Busted", "withTokens": true }),
                vec!["core-001", "core-005-1"],
            ),
            (
                json!({ "complicated": true }),
                json!({ "complexity": ["Complicated", "Busted"] }),
                vec!["core-001", "core-002", "core-003"],
            ),
            (
                json!({ "busted": false }),
                json!({ "complexity": ["Simple", "Standard", "Involved", "Complicated"] }),
                vec!["core-002", "core-003", "core-004", "core-005"],
            ),
            (
                json!({ "complicated": false }),
                json!({ "complexity": ["Simple", "Standard", "Involved"] }),
                vec!["core-004", "core-005"],
            ),
            (
                json!({ "busted": true, "set": "Boss" }),
                json!({ "complexity": "Busted", "set": "Boss" }),
                vec!["boss-001"],
            ),
        ];
        for (alias, levels, drawn) in pools {
            assert_eq!(pool(alias.clone()), drawn, "{alias}");
            assert_eq!(pool(levels.clone()), drawn, "{levels}");
        }
        clear_overrides();
    }

    #[test]
    fn r5558000_a_fused_or_crafted_card_has_no_level() {
        levels_setup();
        let crafted = format!("{CRAFT_ID_PREFIX}core-101");
        for no_script in ["t-1:core-101+core-061", crafted.as_str()] {
            assert_eq!(complexity_of(no_script), None, "{no_script}");
            assert!(!is_busted(no_script) && !is_complicated(no_script), "{no_script}");
        }
        clear_overrides();
    }

    /// A past version of the card `lines` names, at `version`.
    fn past(lines: usize, version: &str) -> CardDef {
        let mut def = card(&id(lines), "Core", &lines.to_string(), false);
        def.id = format!("{}{PAST_ID_MARK}{version}", id(lines));
        def
    }

    #[test]
    fn r5558000_a_past_id_takes_its_versions_level_else_its_cards() {
        levels_setup();
        register_past_defs(vec![
            past(21, "v-levels"),
            past(101, "v-levels"),
            past(61, "v-old"),
            past(101, "v-old"),
            past(41, "v-none"),
        ]);
        // v-levels kept every level's list: core-021 was BUSTED there and core-101 Standard. v-old kept
        // the two lists alone, holding neither card, so its cards were at most Involved. v-none kept none.
        register_shipped(vec![
            ShippedCatalog::new("v-levels", level_defs(), IndexMap::new()).with_card_lists(CardLists {
                busted: vec!["core-021"],
                complicated: vec!["core-021"],
                involved: Some(Vec::new()),
                standard: Some(vec!["core-101"]),
                simple: Some(Vec::new()),
            }),
            ShippedCatalog::new("v-old", level_defs(), IndexMap::new()).with_card_lists(CardLists::default()),
        ]);
        let expected = [
            ("core-021@v-levels", Complexity::Busted),
            ("core-101@v-levels", Complexity::Standard),
            ("core-061@v-old", Complexity::Involved),
            ("core-101@v-old", Complexity::Involved),
            ("core-041@v-none", Complexity::Involved),
        ];
        for (past_id, level) in expected {
            assert_eq!(complexity_of(past_id), Some(level), "{past_id}");
        }
        assert!(is_busted("core-021@v-levels") && !is_busted("core-101@v-levels"));
        // A BUSTED pool that draws past versions draws the BUSTED ones, by either spelling.
        for query in [
            json!({ "complexity": "Busted", "past": "also" }),
            json!({ "busted": true, "past": "also" }),
        ] {
            assert_eq!(
                pool(query.clone()),
                vec!["core-021@v-levels", "core-101"],
                "{query}"
            );
        }
        assert_eq!(
            pool(json!({ "complexity": "Involved", "past": "only" })),
            vec!["core-041@v-none", "core-061@v-old", "core-101@v-old"]
        );
        clear_overrides();
    }

    #[test]
    fn r5558000_a_fold_reads_its_versions_simple_and_level_lists() {
        setup();
        // The version kept core-004 simple and core-005 Standard: the build counts 60 and 3 lines.
        register_shipped(vec![
            ShippedCatalog::new("v-simple", defs(), IndexMap::new()).with_card_lists(CardLists {
                busted: vec!["core-001"],
                complicated: vec!["core-001", "core-002", "core-003"],
                involved: Some(Vec::new()),
                standard: Some(vec!["core-005"]),
                simple: Some(vec!["core-004"]),
            }),
            ShippedCatalog::new("v-two", defs(), IndexMap::new()).with_card_lists(CardLists {
                busted: vec!["core-001"],
                complicated: vec!["core-001", "core-002", "core-003"],
                ..CardLists::default()
            }),
        ]);
        let with_simple = shipped_catalog("v-simple").expect("registered");
        let with_two = shipped_catalog("v-two").expect("registered");
        with_shipped(Some(with_simple), || {
            assert!(is_simple("core-004") && !is_simple("core-005"));
            assert_eq!(complexity_of("core-005"), Some(Complexity::Standard));
            assert_eq!(
                complexity_of("core-004"),
                Some(Complexity::Simple),
                "in no list: Simple"
            );
            assert_eq!(complexity_of("core-001"), Some(Complexity::Busted));
            assert_eq!(pool(json!({ "complexity": "Standard" })), vec!["core-005"]);
        });
        // Outside the fold, the build's count: core-004 has 60 lines, core-005 three.
        assert!(!is_simple("core-004") && is_simple("core-005"));
        assert_eq!(complexity_of("core-004"), Some(Complexity::Involved));
        assert_eq!(complexity_of("core-005"), Some(Complexity::Simple));
        // A fold under lists that kept no simple list reads the build's count, and its levels below
        // Complicated are the build's, at most Involved.
        with_shipped(Some(with_two), || {
            assert!(is_simple("core-005") && !is_simple("core-004"));
            assert_eq!(complexity_of("core-004"), Some(Complexity::Involved));
            assert_eq!(complexity_of("core-005"), Some(Complexity::Simple));
        });
        clear_overrides();
    }
}
