//! BUILD M4-T2 acceptance for SPEC §5.1's catalog query (§5 indexes; B2.2, B2.6, R380, R752, R1149001, R1420;
//! SURFACE §4.4.4, §8).

use jackioh_cards::query::{CardQuery, TRAP_TYPES, query_cost};
use jackioh_cards::{CATALOG, card_def_by_index};
use jackioh_engine::catalog::set_is_open;
use jackioh_engine::testkit::{json_as, register_catalog, with_pool_shift};
use jackioh_engine::{
    CardCost, CardDef, CardDefs, CardType, GLITCH_DEF_ID, RULE_MADE_DEF_IDS, Rarity, SetName, Tag,
};
use serde_json::{Value, json};

fn q(literal: Value) -> CardQuery {
    json_as::<CardQuery>(literal)
}

// Pool order and content are read as they are: the pool probe (#3117) rotates every pool `query` returns.
fn query(args: &CardQuery) -> Vec<&'static CardDef> {
    with_pool_shift(0, || jackioh_cards::query::query(args))
}

fn pool(own_id: &str, args: &CardQuery) -> Vec<&'static CardDef> {
    with_pool_shift(0, || jackioh_cards::query::pool(own_id, args))
}

fn ids_of_defs<'a>(defs: impl IntoIterator<Item = &'a CardDef>) -> Vec<String> {
    defs.into_iter().map(|def| def.id.clone()).collect()
}

fn core_indices<'a>(defs: impl IntoIterator<Item = &'a CardDef>) -> Vec<String> {
    defs.into_iter().filter(|def| def.set == SetName::Core).map(|def| def.index.clone()).collect()
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

fn sorted(mut values: Vec<String>) -> Vec<String> {
    values.sort();
    values
}

/// Meditative #102 Catboy Maid SSR+ (§8.8), in the release's pools though its entry has not landed.
const CATBOY_MAID: &str = "meditative-102";

/// The ids of `wanted` the catalog holds: a §8.8 card joins from the day its entry lands.
fn landed(wanted: &[&str]) -> Vec<String> {
    wanted.iter().filter(|id| CATALOG.get(**id).is_some()).map(|id| (*id).to_string()).collect()
}

/// Every token of the sets that ship but the rule-made ones (R674, R8190008, R1420).
fn token_ids() -> Vec<String> {
    CATALOG
        .values()
        .filter(|def| def.token && !RULE_MADE_DEF_IDS.contains(&def.id.as_str()) && set_is_open(def.set))
        .map(|def| def.id.clone())
        .collect()
}

/// Every non-token def of the sets that ship, in catalog order; no pool reaches the Dormant Starship (R380, R1420, R1857001).
fn non_token() -> Vec<&'static CardDef> {
    CATALOG
        .values()
        .filter(|def| !def.token && !jackioh_engine::catalog::made_by_a_rule(def) && set_is_open(def.set))
        .collect()
}

fn register() {
    register_catalog((*CATALOG).clone());
}

fn reversed_catalog() -> CardDefs {
    CATALOG.iter().rev().map(|(id, def)| (id.clone(), def.clone())).collect()
}

fn parse_float(index: &str) -> f64 {
    index.parse::<f64>().unwrap_or(f64::INFINITY)
}

mod the_cards_layer_surface_5_1_one_query_function {
    use super::*;

    #[test]
    fn r35_r61_field_trap_counts_as_trap_so_trap_types_names_both_types() {
        assert_eq!(TRAP_TYPES.to_vec(), vec![CardType::Trap, CardType::FieldTrap]);
    }
}

mod tokens_are_out_of_every_pool_unless_the_card_names_the_token_pool_5_1 {
    use super::*;

    #[test]
    fn r380_a_plain_query_is_every_set_s_non_token_cards_no_def_token_no_token_tag_no_token_rarity() {
        register();
        let all = query(&q(json!({})));

        assert_eq!(ids_of_defs(all.iter().copied()), ids_of_defs(non_token()));
        assert_eq!(all.iter().filter(|def| def.token).count(), 0);
        assert_eq!(all.iter().filter(|def| def.tags.contains(&Tag::Token)).count(), 0);
        assert_eq!(all.iter().filter(|def| def.rarity == Rarity::Token).count(), 0);
        assert!(!token_ids().is_empty());
        let all_ids = ids_of_defs(all.iter().copied());
        for id in token_ids() {
            assert!(!all_ids.contains(&id), "{id}");
        }
    }

    #[test]
    fn s5_1_query_tags_token_does_return_them_the_card_named_the_pool_itself() {
        register();
        assert_eq!(sorted(ids_of_defs(query(&q(json!({ "tags": ["Token"] }))))), sorted(token_ids()));
    }

    #[test]
    fn s5_1_token_true_and_a_pool_named_by_id_reach_tokens_too_token_false_forbids_them() {
        register();
        assert_eq!(sorted(ids_of_defs(query(&q(json!({ "token": true }))))), sorted(token_ids()));
        assert_eq!(
            sorted(ids_of_defs(query(&q(json!({ "defId": ["core-t-rush", "core-t-sheep"] }))))),
            strings(&["core-t-rush", "core-t-sheep"])
        );
        assert_eq!(
            ids_of_defs(query(&q(json!({ "token": false, "tags": ["Token"] })))),
            Vec::<String>::new()
        );
    }

    #[test]
    fn r380_a_pool_that_names_a_set_keeps_to_it_core_82_ky_s_trial_97_zephyrs() {
        register();
        assert_eq!(
            ids_of_defs(query(&q(json!({ "set": "Core" })))),
            ids_of_defs(non_token().into_iter().filter(|def| def.set == SetName::Core))
        );
        assert_eq!(
            ids_of_defs(query(&q(json!({ "set": "Classic", "tags": ["Book"] })))),
            strings(&[
                "classic-003",
                "classic-012",
                "classic-016",
                "classic-024",
                "classic-029",
                "classic-055",
                "classic-070",
            ])
        );
    }
}

mod r387_exclude_def_id_a_random_pool_never_offers_the_card_that_generated_it_5_1 {
    use super::*;

    #[test]
    fn s5_1_exclude_def_id_removes_a_single_card() {
        register();
        // #57 Conjure KY carries the KY tag itself, so without excludeDefId it is in its own pool.
        assert_eq!(core_indices(query(&q(json!({ "tags": ["KY"] })))), strings(&["31", "51", "57", "82"]));
        assert_eq!(
            core_indices(query(&q(json!({ "tags": ["KY"], "excludeDefId": "core-057" })))),
            strings(&["31", "51", "82"])
        );
        // By id, never by index: Classic+ #57 Book of Stats is not Core #57, and stays in its pools.
        assert!(
            ids_of_defs(query(&q(json!({ "tags": ["Book"], "excludeDefId": "core-057" }))))
                .contains(&"classicplus-057".to_string())
        );
    }

    #[test]
    fn s5_1_exclude_def_id_removes_every_card_in_a_list() {
        register();
        assert_eq!(
            core_indices(query(&q(json!({ "tags": ["KY"], "excludeDefId": ["core-057", "core-082"] })))),
            strings(&["31", "51"])
        );
    }

    #[test]
    fn s5_1_exclude_def_id_composes_with_the_type_rarity_and_cost_filters() {
        register();
        assert_eq!(
            core_indices(query(&q(json!({ "type": TRAP_TYPES, "excludeDefId": "core-018" })))),
            strings(&["41", "60", "71", "85", "96"])
        );
        assert!(
            !ids_of_defs(query(&q(json!({ "rarity": "Mythic", "excludeDefId": "core-096" }))))
                .contains(&"core-096".to_string())
        );
        assert_eq!(
            ids_of_defs(query(&q(json!({ "cost": 1, "tags": ["KY"], "excludeDefId": "core-031" })))),
            strings(&[
                "core-051",
                "classicplus-041",
                "classicplus-042",
                "meditative-045",
                "felinorsvshumans-107",
                "vainglorious-217",
            ])
        );
    }

    #[test]
    fn s5_1_pool_own_id_args_adds_the_caller_s_id_to_exclude_def_id_instead_of_replacing_it() {
        register();
        assert_eq!(
            core_indices(pool("core-057", &q(json!({ "tags": ["KY"] })))),
            strings(&["31", "51", "82"])
        );
        assert_eq!(
            core_indices(pool("core-082", &q(json!({ "tags": ["KY"], "excludeDefId": "core-057" })))),
            strings(&["31", "51"])
        );
    }

    #[test]
    fn s5_1_pool_adds_the_caller_s_id_to_an_exclude_def_id_list_and_to_one_that_already_holds_it() {
        register();
        assert_eq!(
            core_indices(pool(
                "core-082",
                &q(json!({ "tags": ["KY"], "excludeDefId": ["core-057", "core-031"] }))
            )),
            strings(&["51"])
        );
        assert_eq!(
            core_indices(pool("core-057", &q(json!({ "tags": ["KY"], "excludeDefId": "core-057" })))),
            strings(&["31", "51", "82"])
        );
        assert_eq!(
            core_indices(pool(
                "core-057",
                &q(json!({ "tags": ["KY"], "excludeDefId": ["core-031", "core-057"] }))
            )),
            strings(&["51", "82"])
        );
    }

    #[test]
    fn s5_1_pool_own_id_args_is_query_with_own_id_excluded_and_every_other_argument_kept() {
        register();
        let cases = [
            ("core-057", json!({ "tags": ["KY"] })),
            ("core-083", json!({ "rarity": "Legendary" })),
            ("core-096", json!({ "rarity": "Mythic" })),
            ("core-067", json!({ "type": TRAP_TYPES })),
            ("core-054", json!({ "type": "Unit", "costRange": { "min": 3, "max": 4 } })),
            ("core-031", json!({ "cost": 1, "tags": ["KY"] })),
            ("core-059", json!({})),
            ("core-001", json!({ "set": ["Core", "Classic"], "notTags": ["KY"] })),
            ("classicplus-058", json!({ "tags": ["Fruit"] })),
            ("classicplus-023", json!({ "withTokens": true })),
            ("meditative-101", json!({ "luckBased": true })),
        ];
        for (own_id, args) in cases {
            let mut by_hand = args.clone();
            by_hand["excludeDefId"] = json!(own_id);
            let pooled = ids_of_defs(pool(own_id, &q(args)));
            assert_eq!(pooled, ids_of_defs(query(&q(by_hand))), "pool({own_id:?}, …)");
            assert!(!pooled.is_empty(), "pool({own_id:?}, …) is empty");
            assert!(!pooled.contains(&own_id.to_string()), "pool({own_id:?}, …) offers {own_id}");
        }
    }
}

mod the_ky_pool_57_conjure_ky_core_31_51_82_classic_plus_41_42_62_meditative_34_38_45_79_87_and_meditative_plus_20_25_build_m4_t4_row_57_b2_6 {
    use super::*;

    // Tokens are excluded by default (§5.1), keeping out the KY-tagged tokens. A pool naming no set reaches
    // every set that ships (R380, R1420), §8.8, §8.9 and §8.10's KY cards included.
    const KY_POOL: &[&str] = &[
        "core-031",
        "core-051",
        "core-082",
        "classicplus-041",
        "classicplus-042",
        "classicplus-062",
        "meditative-034",
        "meditative-038",
        "meditative-045",
        "meditative-079",
        "meditative-087",
        "meditativeplus-020",
        "meditativeplus-025",
        "stinkyscape-025",
        // Felinors vs Humans.
        "felinorsvshumans-003",
        "felinorsvshumans-004",
        "felinorsvshumans-039",
        "felinorsvshumans-091",
        "felinorsvshumans-092",
        "felinorsvshumans-107",
        "vainglorious-217",
    ];

    #[test]
    fn build_row_57_the_query_a_card_script_writes_returns_exactly_those_fourteen_defs() {
        register();
        assert_eq!(
            ids_of_defs(query(&q(json!({ "tags": ["KY"], "excludeDefId": "core-057" })))),
            strings(KY_POOL)
        );
        assert_eq!(ids_of_defs(pool("core-057", &q(json!({ "tags": ["KY"] })))), strings(KY_POOL));
    }

    #[test]
    fn build_row_51_1_the_ky_pool_excludes_the_ky_tagged_tokens_51_1_and_classic_plus_42_1_and_the_generator_57()
     {
        register();
        let names: Vec<String> =
            pool("core-057", &q(json!({ "tags": ["KY"] }))).iter().map(|def| def.name.clone()).collect();

        assert_eq!(
            names,
            strings(&[
                "KY's Math Equation",
                "KY's Private Tutor",
                "KY's Trial",
                "KY's Constant",
                "KY's Test",
                "KY's Papaya",
                "高考",
                "H1B Printer",
                "Knowledge Breaker",
                "Touched by KY",
                "Tatches the Totem",
                "KY's Competition",
                "KY's Intuition",
                "KY's Tricknology",
                "KY's Pocket Galaxy",
                "KY's Unification Mandate",
                "Whisperer of KY",
                "KY's Log Exp of the FFT",
                "KY's Patented Log 2 Utility",
                "KY, Himself",
                "KY's Archive",
            ])
        );
        assert!(card_def_by_index(SetName::Core, "51.1").tags.contains(&Tag::Ky)); // it really is in the tag …
        assert!(card_def_by_index(SetName::Core, "51.1").token); // … and it really is a token
        assert!(card_def_by_index(SetName::ClassicPlus, "42.1").tags.contains(&Tag::Ky));
        let prime = card_def_by_index(SetName::Meditative, "45.1");
        assert!(prime.tags.contains(&Tag::Ky) && prime.token);
        let kenny = card_def_by_index(SetName::MeditativePlus, "20.1");
        assert!(kenny.tags.contains(&Tag::Ky) && kenny.token);
        let pool_ids = ids_of_defs(pool("core-057", &q(json!({ "tags": ["KY"] }))));
        assert!(!pool_ids.contains(&"core-051-1".to_string()));
        assert!(!pool_ids.contains(&"classicplus-042-1".to_string()));
        assert!(!pool_ids.contains(&"meditative-045-1".to_string()));
        assert!(!pool_ids.contains(&"meditativeplus-020-1".to_string()));
        let exam = card_def_by_index(SetName::Stinkyscape, "4.2");
        assert!(exam.tags.contains(&Tag::Ky) && exam.token);
        assert!(!pool_ids.contains(&"stinkyscape-004-2".to_string()));
        assert!(!pool_ids.contains(&"core-057".to_string()));
    }
}

mod the_trap_pool_67_zoomerbin_oomen_s_radiant_face_every_set_s_traps_and_field_traps {
    use super::*;

    // Both types: "Field Trap counts as Trap" (§8 #51, #85, R35, R61) while the filter matches `def.type`
    // exactly; #67 is no trap, but §5.1 anyway. A pool naming no set holds §8.8's #64, #68 (R1420) and the later sets'.
    const TRAP_POOL: &[&str] = &[
        "core-018",
        "core-041",
        "core-060",
        "core-071",
        "core-085",
        "core-096",
        "classic-005",
        "classic-009",
        "classic-010",
        "classic-014",
        "classic-017",
        "classic-038",
        "classic-052",
        "classic-063",
        "classic-065",
        "classic-072",
        "classic-088",
        "classicplus-001",
        "classicplus-002",
        "classicplus-022",
        "classicplus-074",
        "meditative-064",
        "meditative-068",
        "stinkyscape-005",
        "stinkyscape-022",
        "stinkyscape-131",
        "stinkyscape-135",
        "stinkyscape-138",
        "stinkyscape-139",
        "stinkyscape-144",
        "stinkyscape-174",
        "traininggrounds-013",
        "traininggrounds-014",
        "traininggrounds-024",
        // Stinkyscape+.
        "stinkyscapeplus-031",
        "stinkyscapeplus-043",
        // Felinors vs Humans.
        "felinorsvshumans-056",
        "felinorsvshumans-117",
        "felinorsvshumans-124",
        "felinorsvshumans-129",
        "felinorsvshumans-133",
        "felinorsvshumans-136",
        "felinorsvshumans-142",
        "felinorsvshumans-148",
        "felinorsvshumans-159",
        "vainglorious-006",
        "vainglorious-114",
        "vainglorious-115",
        "vainglorious-195",
        // Vainglorious+ (R9663000).
        "vaingloriousplus-006",
        "vaingloriousplus-020",
    ];

    fn trap_query() -> Vec<&'static CardDef> {
        query(&q(json!({ "type": TRAP_TYPES })))
    }

    #[test]
    fn build_row_67_the_query_a_card_script_writes_returns_exactly_those_defs() {
        register();
        assert_eq!(ids_of_defs(trap_query()), strings(TRAP_POOL));
        assert_eq!(ids_of_defs(pool("core-067", &q(json!({ "type": TRAP_TYPES })))), strings(TRAP_POOL));
    }

    #[test]
    fn s8_67_base_asks_for_a_1_cost_trap_every_core_trap_but_85_classic_63_crop_dusting_and_meditative_64_68()
    {
        register();
        assert_eq!(
            ids_of_defs(query(&q(json!({ "type": TRAP_TYPES, "cost": 1 })))),
            strings(&[
                "core-018",
                "core-041",
                "core-060",
                "core-071",
                "core-096",
                "classic-014",
                "classic-063",
                "meditative-064",
                "meditative-068",
                "stinkyscape-005",
                "stinkyscape-131",
                "stinkyscape-135",
                "stinkyscape-138",
                "stinkyscape-144",
                "traininggrounds-013",
                "traininggrounds-014",
                "traininggrounds-024",
                // Stinkyscape+.
                "stinkyscapeplus-031",
                // Felinors vs Humans.
                "felinorsvshumans-056",
                "felinorsvshumans-117",
                "felinorsvshumans-124",
                "felinorsvshumans-129",
                "felinorsvshumans-133",
                "felinorsvshumans-136",
                "felinorsvshumans-142",
                "felinorsvshumans-148",
                "vainglorious-006",
                "vainglorious-114",
                "vainglorious-115",
            ])
        );
    }

    #[test]
    fn s5_1_the_pool_mixes_both_types_core_18_71_classic_5_38_88_classic_plus_74_and_meditative_68_are_field_traps()
     {
        register();
        let by_type = |kind: CardType| -> Vec<String> {
            ids_of_defs(trap_query().into_iter().filter(|def| def.type_ == kind))
        };

        assert_eq!(
            by_type(CardType::FieldTrap),
            strings(&[
                "core-018",
                "core-071",
                "classic-005",
                "classic-038",
                // Issue #8566 made #65 Ace in the Hole a Field Trap.
                "classic-065",
                "classic-088",
                "classicplus-074",
                "meditative-068",
                "stinkyscape-005",
                "stinkyscape-131",
                "traininggrounds-024",
                "stinkyscapeplus-043",
                "felinorsvshumans-142",
                "vainglorious-195",
            ])
        );
        assert_eq!(
            core_indices(trap_query().into_iter().filter(|def| def.type_ == CardType::Trap)),
            strings(&["41", "60", "85", "96"])
        );
    }

    #[test]
    fn s5_1_asking_for_type_trap_alone_drops_the_field_traps_why_trap_types_exists() {
        register();
        let expected: Vec<String> = TRAP_POOL
            .iter()
            .filter(|id| CATALOG.get(**id).is_some_and(|def| def.type_ == CardType::Trap))
            .map(|id| (*id).to_string())
            .collect();
        assert_eq!(ids_of_defs(query(&q(json!({ "type": "Trap" })))), expected);
        assert_eq!(core_indices(query(&q(json!({ "type": "Trap" })))), strings(&["41", "60", "85", "96"]));
    }
}

mod r35_the_transmogulate_pool_83_every_non_token_legendary_but_83_b2_6 {
    use super::*;

    // R35: "Pool: the Legendary-rarity cards except #83", reaching every set: Meditative's sixteen (§8.8), M+
    // #24 (§8.9), Stinkyscape's 28 (§8.10; not the Dormant Starship, R1857001), Stinkyscape+'s 30 (§8.12; #61
    // Jayaad since issue #5691, R5691005, #154 since #8341) and Felinors vs Humans' 28 (§8.14).
    const R35_POOL: &[&str] = &[
        "core-052",
        "core-085",
        "core-087",
        "core-092",
        "core-093",
        "core-095",
        "classic-004",
        "classic-007",
        "classic-009",
        "classic-028",
        "classic-033",
        "classic-044",
        "classic-045",
        "classic-056",
        "classic-080",
        "classic-085",
        "classicplus-012",
        "classicplus-013",
        "classicplus-019",
        "classicplus-035",
        "classicplus-037",
        "classicplus-042",
        "classicplus-043",
        "classicplus-046",
        "classicplus-047",
        "classicplus-048",
        "classicplus-073",
        "classicplus-075",
        "classicplus-078",
        "meditative-007",
        "meditative-011",
        "meditative-026",
        "meditative-040",
        "meditative-042",
        "meditative-045",
        "meditative-047",
        "meditative-051",
        "meditative-063",
        "meditative-065",
        "meditative-075",
        "meditative-079",
        "meditative-080",
        "meditative-086",
        "meditative-087",
        "meditative-095",
        "meditativeplus-024",
        "stinkyscape-007",
        "stinkyscape-018",
        "stinkyscape-026",
        "stinkyscape-034",
        "stinkyscape-035",
        "stinkyscape-037",
        "stinkyscape-039",
        "stinkyscape-058",
        "stinkyscape-059",
        "stinkyscape-060",
        "stinkyscape-061",
        "stinkyscape-066",
        "stinkyscape-070",
        "stinkyscape-071",
        "stinkyscape-073",
        "stinkyscape-080",
        "stinkyscape-085",
        "stinkyscape-087",
        "stinkyscape-088",
        "stinkyscape-112",
        "stinkyscape-115",
        "stinkyscape-116",
        "stinkyscape-137",
        "stinkyscape-147",
        "stinkyscape-149",
        "stinkyscape-150",
        "stinkyscape-151",
        "stinkyscape-152",
        "stinkyscape-153",
        "stinkyscape-176",
        "traininggrounds-037",
        "traininggrounds-038",
        "traininggrounds-039",
        // Stinkyscape+.
        "stinkyscapeplus-003",
        "stinkyscapeplus-004",
        "stinkyscapeplus-005",
        "stinkyscapeplus-007",
        "stinkyscapeplus-010",
        "stinkyscapeplus-033",
        "stinkyscapeplus-045",
        "stinkyscapeplus-052",
        "stinkyscapeplus-056",
        // R5691005.
        "stinkyscapeplus-061",
        "stinkyscapeplus-064",
        "stinkyscapeplus-075",
        "stinkyscapeplus-084",
        "stinkyscapeplus-090",
        "stinkyscapeplus-095",
        "stinkyscapeplus-098",
        "stinkyscapeplus-106",
        "stinkyscapeplus-114",
        "stinkyscapeplus-119",
        "stinkyscapeplus-123",
        "stinkyscapeplus-125",
        "stinkyscapeplus-127",
        "stinkyscapeplus-131",
        "stinkyscapeplus-139",
        "stinkyscapeplus-142",
        "stinkyscapeplus-145",
        "stinkyscapeplus-148",
        "stinkyscapeplus-154",
        "stinkyscapeplus-157",
        "stinkyscapeplus-160",
        // Felinors vs Humans.
        "felinorsvshumans-002",
        "felinorsvshumans-003",
        "felinorsvshumans-004",
        "felinorsvshumans-016",
        "felinorsvshumans-031",
        "felinorsvshumans-037",
        "felinorsvshumans-039",
        "felinorsvshumans-040",
        "felinorsvshumans-046",
        "felinorsvshumans-050",
        "felinorsvshumans-060",
        "felinorsvshumans-070",
        "felinorsvshumans-075",
        "felinorsvshumans-078",
        "felinorsvshumans-091",
        "felinorsvshumans-098",
        "felinorsvshumans-099",
        "felinorsvshumans-100",
        "felinorsvshumans-109",
        "felinorsvshumans-110",
        "felinorsvshumans-114",
        "felinorsvshumans-115",
        "felinorsvshumans-147",
        "felinorsvshumans-167",
        "felinorsvshumans-185",
        "felinorsvshumans-189",
        "felinorsvshumans-191",
        "felinorsvshumans-192",
        // Stinkyscape++'s ten, since it ships (R5677000).
        "stinkyscapeplusplus-003",
        "stinkyscapeplusplus-006",
        "stinkyscapeplusplus-008",
        "stinkyscapeplusplus-014",
        "stinkyscapeplusplus-016",
        "stinkyscapeplusplus-018",
        "stinkyscapeplusplus-036",
        "stinkyscapeplusplus-037",
        "stinkyscapeplusplus-041",
        "stinkyscapeplusplus-042",
        "vainglorious-004",
        "vainglorious-018",
        "vainglorious-035",
        "vainglorious-036",
        "vainglorious-040",
        "vainglorious-044",
        "vainglorious-054",
        "vainglorious-061",
        "vainglorious-082",
        "vainglorious-097",
        "vainglorious-098",
        "vainglorious-101",
        "vainglorious-102",
        "vainglorious-106",
        "vainglorious-109",
        "vainglorious-120",
        "vainglorious-133",
        "vainglorious-158",
        "vainglorious-162",
        "vainglorious-177",
        "vainglorious-179",
        "vainglorious-191",
        "vainglorious-192",
        "vainglorious-193",
        "vainglorious-196",
        "vainglorious-209",
        "vainglorious-210",
        "vainglorious-211",
        "vainglorious-212",
        "vainglorious-215",
        // Vainglorious+ (R9663000).
        "vaingloriousplus-001",
        "vaingloriousplus-005",
        "vaingloriousplus-011",
        "vaingloriousplus-014",
        "vaingloriousplus-016",
        "vaingloriousplus-022",
    ];

    #[test]
    fn r35_the_filter_a_card_script_writes_returns_exactly_that_list() {
        register();
        assert_eq!(
            ids_of_defs(query(&q(json!({ "rarity": "Legendary", "excludeDefId": "core-083" })))),
            strings(R35_POOL)
        );
        assert_eq!(ids_of_defs(pool("core-083", &q(json!({ "rarity": "Legendary" })))), strings(R35_POOL));
    }

    #[test]
    fn r35_the_pool_is_the_legendary_rarity_set_minus_83_and_nothing_else() {
        register();
        assert_eq!(
            core_indices(query(&q(json!({ "rarity": "Legendary" })))),
            strings(&["52", "83", "85", "87", "92", "93", "95"])
        );
        let legendary = pool("core-083", &q(json!({ "rarity": "Legendary" })));
        assert!(!ids_of_defs(legendary.iter().copied()).contains(&"core-083".to_string()));
        assert!(legendary.iter().all(|def| def.rarity == Rarity::Legendary));
        assert!(legendary.iter().all(|def| !def.token));
    }

    #[test]
    fn r35_narrowed_by_type_for_a_board_replacement_with_field_trap_counting_as_trap() {
        register();
        assert_eq!(
            ids_of_defs(pool("core-083", &q(json!({ "rarity": "Legendary", "type": TRAP_TYPES })))),
            strings(&["core-085", "classic-009"])
        );
        assert_eq!(
            core_indices(pool("core-083", &q(json!({ "rarity": "Legendary", "type": "Unit" })))),
            strings(&["52", "92"])
        );
    }
}

mod r65_pools_and_filters_read_a_definition_s_cost_out_of_play {
    use super::*;

    #[test]
    fn r65_an_x_cost_card_s_query_cost_is_0_and_it_answers_a_cost_0_query() {
        register();
        let x_cards = strings(&[
            "core-024",
            "core-074",
            "classic-087",
            "classicplus-040",
            "classicplus-069",
            "meditative-043",
            "stinkyscape-099",
            "felinorsvshumans-091",
            "felinorsvshumans-112",
            // S++ #23 Probe Swarm, since Stinkyscape++ ships (R5677000).
            "stinkyscapeplusplus-023",
            // VG #155 to #159's Traces, since Vainglorious ships (R8144000, R7767000).
            "vainglorious-155",
            "vainglorious-156",
            "vainglorious-157",
            "vainglorious-158",
            "vainglorious-159",
        ]);
        assert_eq!(
            ids_of_defs(query(&q(json!({}))).into_iter().filter(|def| def.cost == CardCost::X)),
            x_cards
        );
        let cost0 = ids_of_defs(query(&q(json!({ "cost": 0 }))));
        for id in &x_cards {
            assert_eq!(query_cost(&CATALOG[id.as_str()]), 0, "{id}");
            assert!(cost0.contains(id), "{id}");
        }
    }

    #[test]
    fn r65_an_embiggen_card_s_query_cost_is_its_base_price_and_it_answers_that_cost_s_query() {
        register();
        let def = &CATALOG["core-046"];
        assert_eq!(def.cost, CardCost::Embiggen { base: 1, embiggen: 3 });
        assert_eq!(query_cost(def), 1);
        assert!(ids_of_defs(query(&q(json!({ "cost": 1 })))).contains(&"core-046".to_string()));
        assert!(!ids_of_defs(query(&q(json!({ "cost": 3 })))).contains(&"core-046".to_string()));
        let def = &CATALOG["core-059"];
        assert_eq!(def.cost, CardCost::Embiggen { base: 3, embiggen: 5 });
        assert_eq!(query_cost(def), 3);
        for id in ["core-084", "classicplus-036"] {
            let def = &CATALOG[id];
            assert_eq!(def.cost, CardCost::Embiggen { base: 2, embiggen: 4 }, "{id}");
            assert_eq!(query_cost(def), 2, "{id}");
            assert!(ids_of_defs(query(&q(json!({ "cost": 2 })))).contains(&id.to_string()), "{id}");
            assert!(!ids_of_defs(query(&q(json!({ "cost": 4 })))).contains(&id.to_string()), "{id}");
        }
    }

    #[test]
    fn r65_cost_range_reads_the_same_number_so_a_bracket_agrees_with_query_cost_7_51() {
        register();
        // #7 Jewelosco Scarab's "2-cost" Discover and #51's 0-1 / 2 / 3 / 4+ brackets share this read.
        let bracket0to1 = query(&q(json!({ "costRange": { "min": 0, "max": 1 } })));
        assert_eq!(
            ids_of_defs(bracket0to1.iter().copied()),
            ids_of_defs(query(&q(json!({}))).into_iter().filter(|def| query_cost(def) <= 1))
        );
        assert!(ids_of_defs(bracket0to1.iter().copied()).contains(&"core-024".to_string())); // an X card reads as 0
        assert!(
            !ids_of_defs(query(&q(json!({ "costRange": { "min": 4 } })))).contains(&"core-046".to_string())
        ); // an embiggen card reads as 2
    }
}

mod s9_3_r60_pool_order_is_deterministic_so_a_seeded_pick_replays {
    use super::*;

    #[test]
    fn s9_3_two_identical_calls_return_the_same_defs_in_the_same_order() {
        register();
        let first = query(&q(json!({ "type": "Unit", "costRange": { "min": 2, "max": 3 } })));
        let second = query(&q(json!({ "type": "Unit", "costRange": { "min": 2, "max": 3 } })));

        assert_eq!(ids_of_defs(first.iter().copied()), ids_of_defs(second.iter().copied()));
        assert!(first.len() > 1);
    }

    #[test]
    fn r60_a_multi_result_pool_comes_back_in_catalog_order_set_core_classic_classic_plus_meditative_meditative_plus_then_5_index_ascending()
     {
        register();
        let units = query(&q(json!({ "type": "Unit" })));
        // Set ranks: each set's Units follow the set before it in `CATALOG_SETS`.
        let set_rank = |set: SetName| -> f64 {
            match set {
                SetName::Core => 0.0,
                SetName::Classic => 1.0,
                SetName::ClassicPlus => 2.0,
                SetName::Meditative => 3.0,
                SetName::MeditativePlus => 4.0,
                SetName::Stinkyscape => 5.0,
                SetName::TrainingGrounds => 6.0,
                SetName::StinkyscapePlus => 7.0,
                SetName::FelinorsVsHumans => 8.0,
                SetName::StinkyscapePlusPlus => 9.0,
                SetName::Vainglorious => 10.0,
                _ => 11.0,
            }
        };
        let keys: Vec<(f64, f64)> =
            units.iter().map(|def| (set_rank(def.set), parse_float(&def.index))).collect();

        assert!(keys.len() > 1);
        let mut in_order = keys.clone();
        in_order.sort_by(|a, b| {
            a.0.partial_cmp(&b.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        });
        assert_eq!(keys, in_order);
        assert_eq!(
            ids_of_defs(query(&q(json!({ "rarity": "Legendary" })))).first().map(String::as_str),
            Some("core-052")
        );
        let unit_ids = ids_of_defs(units.iter().copied());
        let position = |id: &str| unit_ids.iter().position(|unit| unit == id);
        assert!(position("classic-002") > position("core-100"));
    }

    #[test]
    fn s9_3_the_order_does_not_depend_on_the_order_the_registry_handed_the_defs_over() {
        register();
        let forward = ids_of_defs(query(&q(json!({}))));

        register_catalog(reversed_catalog());
        let reversed = ids_of_defs(query(&q(json!({}))));
        let ky = core_indices(query(&q(json!({ "tags": ["KY"], "excludeDefId": "core-057" }))));
        register_catalog((*CATALOG).clone());

        assert_eq!(reversed, forward);
        assert_eq!(ky, strings(&["31", "51", "82"]));
    }

    // §9.3, R60: the pool order is "a strict total order … never depends on the order the registry happened
    // to hand the defs over", so a seeded `rng.pick`/`shuffle` over a pool replays identically.
    #[test]
    fn s9_3_the_token_pool_s_order_is_insertion_independent() {
        register();
        let forward = ids_of_defs(query(&q(json!({ "tags": ["Token"] }))));

        register_catalog(reversed_catalog());
        let reversed = ids_of_defs(query(&q(json!({ "tags": ["Token"] }))));
        register_catalog((*CATALOG).clone());

        assert_eq!(reversed, forward);
    }
}

mod r382_the_fruit_pool_holds_the_five_grapes_a_pool_that_takes_every_token_takes_them_all_b2_6 {
    use super::*;

    const GRAPES: &[&str] = &[
        "classicplus-065-1",
        "classicplus-065-2",
        "classicplus-065-3",
        "classicplus-065-4",
        "classicplus-065-5",
    ];

    /// Fruit-tagged tokens that are no Grape (R382: a plain Fruit pool's only tokens are Grapes; R7372000).
    const OTHER_FRUIT_TOKENS: &[&str] =
        &["stinkyscapeplus-006-1", "stinkyscapeplus-t-ai-01", "stinkyscapeplus-t-ai-02"];

    #[test]
    fn r382_a_fruit_pool_is_every_non_token_fruit_card_and_the_five_grapes_the_generating_card_excluded() {
        register();
        // Core #47, Classic+'s Fruit cards and the Grapes, each after its defining card; a set not shipped is in no pool (R1420).
        let expected: Vec<String> = CATALOG
            .values()
            .filter(|def| set_is_open(def.set))
            .filter(|def| def.tags.contains(&Tag::Fruit) && (!def.token || GRAPES.contains(&def.id.as_str())))
            .map(|def| def.id.clone())
            .filter(|id| id != "classicplus-058")
            .collect();
        assert_eq!(ids_of_defs(pool("classicplus-058", &q(json!({ "tags": ["Fruit"] })))), expected);
        let tokens: Vec<String> = expected
            .iter()
            .filter(|id| CATALOG.get(id.as_str()).is_some_and(|def| def.token))
            .cloned()
            .collect();
        assert_eq!(tokens, strings(GRAPES));
        let pool_ids = ids_of_defs(pool("classicplus-058", &q(json!({ "tags": ["Fruit"] }))));
        for other in OTHER_FRUIT_TOKENS {
            assert!(
                CATALOG.get(*other).is_some_and(|def| def.token && def.tags.contains(&Tag::Fruit)),
                "{other}"
            );
            assert!(!pool_ids.contains(&other.to_string()), "{other} is in no Fruit pool");
        }
        assert!(ids_of_defs(query(&q(json!({ "tags": ["Fruit"] })))).contains(&"core-047".to_string()));
    }

    #[test]
    fn r382_no_other_pool_reaches_a_grape_not_a_plain_pool_not_a_spell_pool_not_a_rarity_pool() {
        register();
        for args in [
            json!({}),
            json!({ "type": "Spell" }),
            json!({ "rarity": "Common" }),
            json!({ "cost": 1 }),
            json!({ "tags": ["KY"] }),
        ] {
            let got = ids_of_defs(query(&q(args.clone())));
            let reached: Vec<&str> =
                GRAPES.iter().copied().filter(|id| got.contains(&(*id).to_string())).collect();
            assert_eq!(reached, Vec::<&str>::new(), "{args}");
        }
    }

    #[test]
    fn r382_classic_plus_23_dropshipping_s_pool_takes_every_card_and_every_token_of_every_set_but_itself() {
        register();
        let every = ids_of_defs(pool("classicplus-023", &q(json!({ "withTokens": true }))));
        // R674, R8190008, R1857001: no pool takes a rule-made id; R1420: unshipped sets none.
        let open = CATALOG.values().filter(|def| set_is_open(def.set)).count();
        assert_eq!(every.len(), open - 1 - RULE_MADE_DEF_IDS.len());
        assert!(!every.contains(&"classicplus-023".to_string()));
        assert!(!every.contains(&GLITCH_DEF_ID.to_string()));
        assert!(!every.contains(&"stinkyscape-t-dormant-starship".to_string()));
        for id in GRAPES.iter().copied().chain([
            "classicplus-019-3",
            "classicplus-t-ai-01",
            "core-t-coin",
            "core-051-1",
        ]) {
            assert!(every.contains(&id.to_string()), "{id}");
        }
    }
}

mod r1444_the_luck_based_pool_meditative_101_gachaholic {
    use super::*;
    use jackioh_cards::query::luck_based;
    use jackioh_engine::{KeywordKind, has_keyword};

    fn reads_as_luck_based(def: &CardDef) -> bool {
        !def.token
            && [&def.base, &def.radiant].into_iter().any(|face| {
                has_keyword(&face.keywords, KeywordKind::Lucky)
                    || face.text.to_lowercase().contains("flip a coin")
            })
    }

    #[test]
    fn r1444_the_luck_based_pool_is_exactly_the_non_token_cards_that_print_lucky_or_flip_a_coin() {
        register();
        // `query::luck_based()` names no set (R1420). It holds the earlier sets' eight, C+ #16 (base face flips a
        // coin, R1440, R3140002), Meditative #36 and #86 and #102 (Lucky 1). #65 (R1084, R781004) and Core #42
        // (R831014) print no Lucky 1.
        assert_eq!(luck_based(), q(json!({ "luckBased": true })));
        let mut pool = strings(&[
            "core-004",
            "core-023",
            "classic-065",
            "classicplus-016",
            "classicplus-025",
            "classicplus-053",
            "classicplus-065",
            "classicplus-066",
            "meditative-036",
            // S01 (R3551001): #54 Money Machine, a coin each end of turn.
            "meditative-054",
            "meditative-086",
        ]);
        pool.extend(landed(&[CATBOY_MAID]));
        // R1857000: the Stinkyscape set's; Flak mk5 (R7203003), Miners mk3 to mk5 (R5382003), and #39 and
        // #164, Lucky 2 on Radiant (R9131019, R9131014).
        pool.extend(landed(&[
            "stinkyscape-039",
            "stinkyscape-061",
            "stinkyscape-064",
            "stinkyscape-065",
            "stinkyscape-066",
            "stinkyscape-077",
            "stinkyscape-112",
            "stinkyscape-145",
            "stinkyscape-153",
            "stinkyscape-164",
            "stinkyscape-166",
            "stinkyscape-167",
        ]));
        // Training Grounds.
        pool.extend(landed(&["traininggrounds-049"]));
        // Stinkyscape+.
        pool.extend(landed(&["stinkyscapeplus-020", "stinkyscapeplus-025", "stinkyscapeplus-055"]));
        // Felinors vs Humans.
        pool.extend(landed(&["felinorsvshumans-093"]));
        // Stinkyscape++ (R5677000): #18 Ice Miner mk5 and #38 Chancemaker, each Lucky 1.
        pool.extend(landed(&["stinkyscapeplusplus-018", "stinkyscapeplusplus-038"]));
        // Vainglorious (R8144000): #51 GIGA Drake, #197 Tempo Discard and #206 Crackle.
        pool.extend(landed(&["vainglorious-051", "vainglorious-197", "vainglorious-206"]));
        // Vainglorious+ (R9663000): #21 Go Big or Go Home.
        pool.extend(landed(&["vaingloriousplus-021"]));
        assert_eq!(ids_of_defs(query(&luck_based())), pool);
        let expected: Vec<String> =
            ids_of_defs(CATALOG.values().filter(|def| set_is_open(def.set) && reads_as_luck_based(def)));
        assert_eq!(sorted(ids_of_defs(query(&luck_based()))), sorted(expected.clone()));
        // #40 Feng Shui rolls none (R3140000); #101 gives Lucky and prints none; C+ #16 flips a coin on its base face.
        assert!(expected.contains(&"classicplus-016".to_string()));
        assert!(expected.contains(&"meditative-036".to_string()));
        assert!(!expected.contains(&"meditative-040".to_string()));
        assert!(!expected.contains(&"meditative-101".to_string()));
    }
}

mod r3140002_conjure_rush_token_plus_flips_a_coin {
    use super::*;
    use jackioh_cards::query::luck_based;

    #[test]
    fn r3140002_its_base_face_says_flip_a_coin_so_it_is_in_the_luck_based_pool_and_its_radiant_face_flips_nothing()
     {
        register();
        let def = CATALOG.get("classicplus-016").expect("Conjure Rush Token+");
        assert!(def.base.text.contains("Flip a coin"), "{}", def.base.text);
        assert!(!def.radiant.text.to_lowercase().contains("flip a coin"), "{}", def.radiant.text);
        assert!(ids_of_defs(query(&luck_based())).contains(&"classicplus-016".to_string()));
    }
}

mod the_1_1_pool_m51_devin_bot_s_cry_every_printed_1_1_unit_tokens_included_r1080 {
    use super::*;
    use jackioh_engine::testkit::{preview_every_set, set_ships};

    // `stats` reads the printed base face (R1080): a face printing none never matches, so Spells and stat-less
    // backrow cards are out. Tokens join through `withTokens`. Order: set, then index, tokens after cards (R380, R1420).
    const ONE_ONE_POOL: &[&str] = &[
        "core-003",
        "core-004",
        "core-007",
        "core-015",
        "core-050",
        "core-086",
        "core-t-felinor",
        "core-t-sheep",
        "classic-027",
        "classic-033",
        "classic-082",
        "classicplus-006",
        "classicplus-076",
    ];

    /// Meditative's printed 1/1 Units (§8.8; no token prints 1/1), taken once the set ships (R1420), #102 once its entry lands.
    const MEDITATIVE_ONE_ONES: &[&str] = &[
        "meditative-051",
        "meditative-065",
        "meditative-067",
        "meditative-082",
        "meditative-084",
        "meditative-088",
        "meditative-091",
        "meditative-093",
        "meditative-101",
    ];

    /// Stinkyscape's printed 1/1 Units (§8.10; no token prints 1/1), taken since its release (R1857000).
    const STINKYSCAPE_ONE_ONES: &[&str] = &["stinkyscape-038", "stinkyscape-081", "stinkyscape-098"];
    /// R7203003: Training Grounds' printed 1/1 Units.
    /// Issue #8566 made #22 Right-Hand Felinor 1/1.
    const TRAINING_GROUNDS_ONE_ONES: &[&str] = &["traininggrounds-005", "traininggrounds-022"];
    /// Stinkyscape+'s printed 1/1 Units, its tokens #26.1 and #27.1 last in the catalog order.
    const STINKYSCAPE_PLUS_ONE_ONES: &[&str] = &[
        "stinkyscapeplus-011",
        "stinkyscapeplus-012",
        "stinkyscapeplus-026-1",
        "stinkyscapeplus-027-1",
        "stinkyscapeplus-060",
        "stinkyscapeplus-115",
    ];
    /// Felinors vs Humans' printed 1/1 Units, #112's after its card (R5482008).
    const FELINORS_VS_HUMANS_ONE_ONES: &[&str] = &[
        "felinorsvshumans-011",
        "felinorsvshumans-035",
        "felinorsvshumans-047",
        "felinorsvshumans-076",
        "felinorsvshumans-097",
        "felinorsvshumans-101",
        "felinorsvshumans-112-1",
        "felinorsvshumans-112-5",
        "felinorsvshumans-112-9",
        "felinorsvshumans-113",
    ];
    /// Vainglorious's printed 1/1 Units, taken since its release (R8144000): the five Mobile Losers (#4.1 to
    /// #4.5), #13.1, #79 (issue #9686) and #83. #154 left them in issue #9280. Then Vainglorious+'s two.
    const VAINGLORIOUS_ONE_ONES: &[&str] = &[
        "vainglorious-004-1",
        "vainglorious-004-2",
        "vainglorious-004-3",
        "vainglorious-004-4",
        "vainglorious-004-5",
        "vainglorious-013-1",
        "vainglorious-079",
        "vainglorious-083",
        // Vainglorious+ (R9663000).
        "vaingloriousplus-004-2",
        "vaingloriousplus-019",
    ];

    #[test]
    fn r1080_the_one_one_pool_is_every_printed_1_1_unit_tokens_included() {
        register();
        let mut expected = strings(ONE_ONE_POOL);
        expected.extend(strings(MEDITATIVE_ONE_ONES));
        expected.extend(landed(&[CATBOY_MAID]));
        expected.extend(strings(STINKYSCAPE_ONE_ONES));
        expected.extend(strings(TRAINING_GROUNDS_ONE_ONES));
        expected.extend(strings(STINKYSCAPE_PLUS_ONE_ONES));
        expected.extend(strings(FELINORS_VS_HUMANS_ONE_ONES));
        expected.extend(strings(VAINGLORIOUS_ONE_ONES));
        assert_eq!(
            ids_of_defs(query(&q(json!({
                "type": "Unit",
                "stats": { "attack": 1, "health": 1 },
                "withTokens": true,
            })))),
            expected
        );
    }

    /// A preview of every set opens the held sets (R1420) and leaves the shipped sets' 1/1 Units alone.
    #[test]
    fn r1080_r1420_a_preview_of_every_set_leaves_the_shipped_sets_1_1_units_as_they_are() {
        register();
        let _guard = preview_every_set();
        let mut expected = strings(ONE_ONE_POOL);
        expected.extend(strings(MEDITATIVE_ONE_ONES));
        expected.extend(landed(&[CATBOY_MAID]));
        expected.extend(strings(STINKYSCAPE_ONE_ONES));
        expected.extend(strings(TRAINING_GROUNDS_ONE_ONES));
        expected.extend(strings(STINKYSCAPE_PLUS_ONE_ONES));
        expected.extend(strings(FELINORS_VS_HUMANS_ONE_ONES));
        expected.extend(strings(VAINGLORIOUS_ONE_ONES));
        let ones = query(&q(json!({
            "type": "Unit",
            "stats": { "attack": 1, "health": 1 },
            "withTokens": true,
        })));
        assert_eq!(ids_of_defs(ones.into_iter().filter(|def| set_ships(def.set))), expected);
    }
}

mod r1178001_the_embiggen_pool_meditative_plus_23_enormous_elderberry {
    use super::*;
    use jackioh_cards::query::embiggen_cards;
    use jackioh_engine::{is_embiggen_card, set_ships};

    #[test]
    fn r1178001_the_embiggen_pool_is_the_eight_shipped_cards_with_two_prices() {
        register();
        assert_eq!(embiggen_cards(), q(json!({ "embiggen": true })));
        let shipped = strings(&[
            "core-046",
            "core-056",
            "core-059",
            "core-084",
            "classicplus-036",
            "meditative-021",
            "meditative-046",
            "meditative-081",
        ]);
        if !set_ships(SetName::MeditativePlus) {
            assert_eq!(ids_of_defs(query(&embiggen_cards())), shipped);
        }
        let expected: Vec<String> = ids_of_defs(
            CATALOG.values().filter(|def| set_is_open(def.set) && !def.token && is_embiggen_card(def)),
        );
        assert_eq!(sorted(ids_of_defs(query(&embiggen_cards()))), sorted(expected));
        let others = query(&q(json!({ "embiggen": false })));
        assert!(others.iter().all(|def| !is_embiggen_card(def)));
        assert_eq!(others.len() + query(&embiggen_cards()).len(), query(&q(json!({}))).len());
    }
}

mod r1878000_the_starship_piece_pool_stinkyscape_124_jlockeeds_shipbuilding_grant {
    use super::*;
    use jackioh_cards::query::starship_pieces;
    use jackioh_engine::{DORMANT_STARSHIP_DEF_ID, KeywordKind, has_keyword};

    #[test]
    fn r1878000_the_starship_piece_pool_is_the_forty_five_stinkyscape_cards_that_print_the_keyword() {
        register();
        // The script's query names its set so it reaches the pieces while held (R1420); not the Dormant Starship, Golem or AI card.
        assert_eq!(starship_pieces(), q(json!({ "set": "Stinkyscape", "keywords": ["Starship Piece"] })));
        let expected: Vec<String> = [
            38, 40, 43, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 90,
            93, 98, 100, 101, 104, 105, 106, 107, 108, 122, 131, 132, 133, 134, 136, 140, 141, 142, 143, 175,
            177,
        ]
        .iter()
        .map(|n| format!("stinkyscape-{n:03}"))
        .collect();
        assert_eq!(ids_of_defs(query(&starship_pieces())), expected);
        let printing: Vec<String> = ids_of_defs(CATALOG.values().filter(|def| {
            def.set == SetName::Stinkyscape
                && !def.token
                && has_keyword(&def.base.keywords, KeywordKind::StarshipPiece)
        }));
        assert_eq!(sorted(ids_of_defs(query(&starship_pieces()))), sorted(printing));
        assert!(!ids_of_defs(query(&starship_pieces())).contains(&DORMANT_STARSHIP_DEF_ID.to_string()));
    }
}

mod the_named_pools_spec_cards_3804 {
    use super::*;
    use jackioh_cards::query::{
        POOLS, embiggen_cards, jlockeed_cards, luck_based, prime_cards, starship_pieces,
    };

    /// #3804: a one-part pool, as `spec/CARDS.md` lists it, is its query whole under the empty label (no heading).
    #[test]
    fn a_one_part_pool_is_its_query_whole_under_no_label() {
        register();
        for (name, args) in [
            ("luck-based", luck_based()),
            ("embiggen", embiggen_cards()),
            ("starship-pieces", starship_pieces()),
            ("jlockeed", jlockeed_cards()),
            ("prime", prime_cards()),
        ] {
            let pool =
                POOLS.iter().find(|pool| pool.name == name).unwrap_or_else(|| panic!("POOLS has no {name}"));
            let parts: Vec<(&str, Vec<String>)> = with_pool_shift(0, || (pool.parts)())
                .into_iter()
                .map(|(label, members)| (label, ids_of_defs(members)))
                .collect();
            let whole = ids_of_defs(query(&args));
            assert!(!whole.is_empty(), "{name} holds no card");
            assert_eq!(parts, vec![("", whole)], "{name}");
        }
    }
}

/// R5680001: the Miner pool reads the tag, not the name; R5677000: since the set ships, its six Miners are in it.
mod r5680001_the_miner_pool_reads_the_tag {
    use super::*;
    use jackioh_cards::query::miners;

    const SHIPPED_MINERS: [&str; 5] =
        ["stinkyscape-062", "stinkyscape-063", "stinkyscape-064", "stinkyscape-065", "stinkyscape-066"];
    const SPP_MINERS: [&str; 6] = [
        "stinkyscapeplusplus-013",
        "stinkyscapeplusplus-014",
        "stinkyscapeplusplus-015",
        "stinkyscapeplusplus-016",
        "stinkyscapeplusplus-017",
        "stinkyscapeplusplus-018",
    ];
    const MINERAL_LAUNCHER: &str = "stinkyscapeplusplus-005";

    #[test]
    fn r5680001_every_card_of_the_pool_carries_the_tag_and_a_name_holding_miner_is_not_enough() {
        register();
        let pool = ids_of_defs(query(&miners()));
        assert!(!pool.is_empty());
        for id in &pool {
            assert!(CATALOG[id.as_str()].tags.contains(&Tag::Miner), "{id}");
        }
        assert!(CATALOG[MINERAL_LAUNCHER].name.contains("Miner"));
        assert!(!CATALOG[MINERAL_LAUNCHER].tags.contains(&Tag::Miner));
    }

    #[test]
    fn r5677000_since_the_set_ships_its_six_miners_join_the_five_and_mineral_launcher_does_not() {
        register();
        let pool = ids_of_defs(query(&miners()));
        let expected: Vec<&str> = SHIPPED_MINERS.iter().chain(SPP_MINERS.iter()).copied().collect();
        assert_eq!(pool, strings(&expected));
        assert!(!pool.contains(&MINERAL_LAUNCHER.to_string()));
    }
}

/// R7778003: the Traces pool is VG #155 to #159, read off the tag and the set, though the set has not shipped.
mod r7778003_the_traces_pool {
    use super::*;
    use jackioh_cards::query::traces;

    const TRACES: [&str; 5] =
        ["vainglorious-155", "vainglorious-156", "vainglorious-157", "vainglorious-158", "vainglorious-159"];

    #[test]
    fn r7778003_the_pool_is_the_five_traces_in_index_order() {
        register();
        assert_eq!(ids_of_defs(query(&traces())), strings(&TRACES));
    }
}

/// R7774002 (VG #136 Shoe Seller): the Boots pool is the Items whose name holds "Boots", Boots on the Ground
/// (no Item) left out; its set ships since R8144000.
mod r7774002_the_boots_pool_is_the_items_named_boots {
    use super::*;
    use jackioh_cards::query::boots;

    const BOOTS: [&str; 3] = ["vainglorious-015", "vainglorious-134", "vainglorious-135"];

    #[test]
    fn r7774002_sprint_travel_and_journey_boots() {
        register();
        let found = ids_of_defs(query(&boots()));
        assert_eq!(found, BOOTS.map(str::to_string).to_vec());
    }
}
