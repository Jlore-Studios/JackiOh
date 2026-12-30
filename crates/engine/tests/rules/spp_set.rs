//! F #5680 (R5680000 to R5680002): the Stinkyscape++ row, held while wave 1 built it and shipped by its release
//! (#5677, R5677000), the Miner tag and `ResourceDef.rolls`. Pool and deck tests use this file's fixtures; the
//! entry count reads the real catalog.

use std::collections::BTreeSet;

use jackioh_engine::catalog::{deckable, set_is_open};
use jackioh_engine::config::ICE_MINER_ODDS;
use jackioh_engine::effects::gain_resources;
use jackioh_engine::resources::{resource_def_ids, roll_ice_miner, roll_resource};
use jackioh_engine::state::validate_deck;
use jackioh_engine::testkit::*;
use jackioh_engine::wire::{SET_TABLE, SetRow, SetStage, set_row, shadow_ban_ceiling};

use crate::rules::fixtures::catalog::spell_def;
use crate::rules::fixtures::harness::{json_of, run_effect, setup_catalog};
use crate::rules::fixtures::resources::{RARE, RESOURCES, resources_catalog};

const SPP: SetName = SetName::StinkyscapePlusPlus;
const SPP_NAME: &str = "Stinkyscape++";
const SEGMENT: &str = "stinkyscapeplusplus";
const ABBREVIATION: &str = "S++";
const SHARE: (usize, usize) = (1, 5);
const NON_TOKEN_CARDS: usize = 43;
/// SPP1: 43 numbered cards, the two Waters, one token.
const CATALOG_ENTRIES: usize = 46;
const SHADOW_BAN_CEILING: usize = 8;

/// A fixture Resource that never rolls (`rolls: false`), as the set's Water.
const STILL_WATER: &str = "fx-res-still-water";
/// Past `fixtures/resources.rs`'s indices.
const STILL_WATER_INDEX: i32 = 18417;
/// Rolls over all Resources the roll test draws.
const ROLLS: usize = 2000;
/// R5680002: the Ice Miners' table adds to this.
const ODDS_TOTAL: i32 = 100;
/// SPP2 #17: Water's and Heavy Water's chances.
const WATER_PERCENT: i32 = 75;
const HEAVY_WATER_PERCENT: i32 = 25;
const WATER: &str = "stinkyscapeplusplus-t-water";
const HEAVY_WATER: &str = "stinkyscapeplusplus-t-heavy-water";
/// The tag the set's six Miners carry (R5680001), which the pool fixtures carry too.
const MINER: &str = "Miner";
/// A set Miner fixture, at S++ #13's id.
const SPP_CARD: &str = "stinkyscapeplusplus-013";
/// A set token fixture, at Water's id.
const SPP_TOKEN: &str = WATER;
/// A shipped Core Miner fixture, which those pools reach.
const CORE_MINER: &str = "spp-set-core-miner";
/// Shipped vanilla Core Units (`fx-1`…) to fill a deck around one card.
const DECK_FILL: i32 = 19;
/// How far the Water share of `ROLLS` plain rolls may stray from `WATER_PERCENT`.
const ODDS_SLACK: i32 = 4;
/// Extra rolls a strongly lucky (or, negated, unlucky) Ice Miner takes.
const LUCK: i32 = 12;

/// R5680000, R5677000: the set's row, held while wave 1 built it and shipped by its release (#5677): pools
/// naming no set reach its cards, a deck holds them, a preview changes nothing.
mod r5680000_r5677000_the_set_held_then_shipped {
    use super::*;

    #[test]
    fn r5680000_r5677000_its_row_ships_with_its_segment_abbreviation_and_share() {
        assert_eq!(
            *set_row(SPP),
            SetRow {
                set: SPP,
                stage: SetStage::Shipped,
                segment: SEGMENT,
                abbreviation: Some(ABBREVIATION),
                shadow_ban_share: Some(SHARE),
            }
        );
        assert_eq!(SPP.as_str(), SPP_NAME);
        assert_eq!(json_of(SPP), json!(SPP_NAME));
        let parsed: SetName = serde_json::from_value(json!(SPP_NAME)).expect("the set's name parses");
        assert_eq!(parsed, SPP);
    }

    #[test]
    fn r5680000_its_row_comes_just_before_vainglorious_and_after_felinors_vs_humans() {
        let rows: Vec<SetName> = SET_TABLE.iter().map(|row| row.set).collect();
        assert_eq!(
            rows[rows.len() - 6..],
            [
                SPP,
                SetName::Vainglorious,
                SetName::PuzzleBox,
                SetName::Battlegrounds,
                SetName::VaingloriousPlus,
                SetName::JloreJlards
            ]
        );
        let at = |set: SetName| CATALOG_SETS.iter().position(|listed| *listed == set);
        assert_eq!(at(SPP), at(SetName::FelinorsVsHumans).map(|place| place + 1));
        assert_eq!(
            CATALOG_SETS[CATALOG_SETS.len() - 3..],
            [SPP, SetName::Vainglorious, SetName::VaingloriousPlus]
        );
    }

    /// It was the newest set (R1371) until Vainglorious shipped after it (#8144, R8144000).
    #[test]
    fn r5677000_it_ships_open_two_before_the_newest_set() {
        assert!(set_ships(SPP));
        assert_eq!(SHIPPED_SETS.iter().rev().nth(2), Some(&SPP));
        assert!(set_is_open(SPP));
        assert_eq!(newest_shipped_set(), SetName::VaingloriousPlus);
        assert_eq!(LeanPick::parse(SPP_NAME), Some(LeanPick::Set(SPP)));
        assert!(LeanPick::choices().contains(&LeanPick::Set(SPP)));
        assert_eq!(LeanPick::Newest.resolve(), SetName::VaingloriousPlus);
    }

    #[test]
    fn r5680000_its_shadow_ban_holds_at_most_a_fifth_of_its_43_cards() {
        assert_eq!(shadow_ban_ceiling(SPP, NON_TOKEN_CARDS), Some(SHADOW_BAN_CEILING));
    }

    #[test]
    fn r5677000_a_pool_that_names_no_set_draws_its_cards() {
        register();
        let ids = pool_ids(json!({}));
        assert!(
            ids.contains(&CORE_MINER.to_string()),
            "setup: the pool draws shipped cards"
        );
        assert_eq!(of_the_set(&ids), vec![SPP_CARD.to_string()]);
    }

    #[test]
    fn r5677000_a_pool_with_tokens_draws_its_cards_and_tokens() {
        register();
        let drawn: BTreeSet<String> = of_the_set(&pool_ids(json!({ "withTokens": true })))
            .into_iter()
            .collect();
        assert_eq!(drawn, names(&[SPP_CARD, SPP_TOKEN]));
    }

    #[test]
    fn r5677000_a_tag_pool_draws_its_cards() {
        register();
        let ids = pool_ids(json!({ "tags": [MINER] }));
        assert!(ids.contains(&CORE_MINER.to_string()), "setup: the tag pool draws");
        assert_eq!(of_the_set(&ids), vec![SPP_CARD.to_string()]);
    }

    #[test]
    fn r5680000_a_pool_that_names_the_set_or_its_cards_reaches_them() {
        register();
        assert_eq!(pool_ids(json!({ "set": SPP_NAME })), vec![SPP_CARD.to_string()]);
        let named: BTreeSet<String> = pool_ids(json!({ "defId": [SPP_CARD, SPP_TOKEN] }))
            .into_iter()
            .collect();
        assert_eq!(named, names(&[SPP_CARD, SPP_TOKEN]));
    }

    #[test]
    fn r5677000_its_cards_are_deckable_and_its_tokens_are_not() {
        register();
        let catalog: CardDefs = registered_catalog().clone();
        assert!(deckable(&catalog[SPP_CARD]));
        assert!(!deckable(&catalog[SPP_TOKEN]));
        assert!(deckable(&catalog[CORE_MINER]), "setup: a shipped card is");
    }

    #[test]
    fn r5677000_a_deck_holding_one_of_its_cards_is_valid() {
        register();
        let catalog: CardDefs = registered_catalog().clone();
        let mut deck: Vec<String> = (1..=DECK_FILL).map(|n| format!("fx-{n}")).collect();
        deck.push(CORE_MINER.to_string());
        let size = i32::try_from(deck.len()).expect("a deck's size fits");
        assert!(
            validate_deck(&deck, &catalog, "p1", size).is_ok(),
            "setup: the shipped deck passes"
        );
        deck.pop();
        deck.push(SPP_CARD.to_string());
        assert!(validate_deck(&deck, &catalog, "p1", size).is_ok(), "{deck:?}");
    }

    #[test]
    fn r5677000_a_preview_of_it_or_another_set_changes_nothing() {
        register();
        {
            let _preview = preview_sets(&[SPP, SetName::Boss]);
            assert!(set_is_open(SPP));
            assert_eq!(newest_shipped_set(), SetName::VaingloriousPlus);
            assert_eq!(of_the_set(&pool_ids(json!({}))), vec![SPP_CARD.to_string()]);
        }
        assert!(set_is_open(SPP));
        assert_eq!(of_the_set(&pool_ids(json!({}))), vec![SPP_CARD.to_string()]);
    }

    #[test]
    fn r5677000_the_catalog_holds_its_46_entries_under_its_segment() {
        let catalog: CardDefs = serde_json::from_str(include_str!("../../../cards/catalog.json"))
            .expect("crates/cards/catalog.json parses as CardDefs");
        let entries: Vec<&CardDef> = catalog.values().filter(|def| def.set == SPP).collect();
        assert_eq!(entries.len(), CATALOG_ENTRIES);
        assert_eq!(entries.iter().filter(|def| !def.token).count(), NON_TOKEN_CARDS);
        let strays: Vec<&str> = entries
            .iter()
            .filter(|def| !def.id.starts_with(&format!("{SEGMENT}-")))
            .map(|def| def.id.as_str())
            .collect();
        assert_eq!(strays, Vec::<&str>::new());
    }

    fn face() -> Value {
        json!({ "attack": 1, "health": 1, "keywords": [], "text": "set fixture" })
    }

    fn set_fixture(id: &str, set: &str, index: &str, token: bool) -> CardDef {
        let mut tags = vec![MINER];
        if token {
            tags.push("Token");
        }
        json_as(json!({
            "id": id,
            "index": index,
            "name": format!("Set fixture {id}"),
            "set": set,
            "type": "Unit",
            "tags": tags,
            "rarity": if token { "Token" } else { "Common" },
            "token": token,
            "cost": 1,
            "base": face(),
            "radiant": face(),
        }))
    }

    /// The fixture catalog plus the set's two fixtures and a shipped Core Miner.
    fn register() {
        setup_catalog();
        let mut catalog: CardDefs = registered_catalog().clone();
        for def in [
            set_fixture(SPP_CARD, SPP_NAME, "13", false),
            set_fixture(SPP_TOKEN, SPP_NAME, "T-water", true),
            set_fixture(CORE_MINER, "Core", "5677000", false),
        ] {
            catalog.insert(def.id.clone(), def);
        }
        register_catalog(catalog);
    }

    fn pool_ids(args: Value) -> Vec<String> {
        query(&json_as(args)).iter().map(|def| def.id.clone()).collect()
    }

    /// The set's cards among `ids`.
    fn of_the_set(ids: &[String]) -> Vec<String> {
        ids.iter()
            .filter(|id| id.starts_with(&format!("{SEGMENT}-")))
            .cloned()
            .collect()
    }

    fn names(list: &[&str]) -> BTreeSet<String> {
        list.iter().map(|name| name.to_string()).collect()
    }
}

mod r5680001_the_miner_tag {
    use super::*;

    /// A name's tag, if any.
    fn tag_named(name: &str) -> Option<Tag> {
        serde_json::from_value(json!(name)).ok()
    }

    #[test]
    fn r5680001_miner_is_a_tag_as_named_after_losecon_with_token_still_last() {
        let at = |tag: Tag| Tag::ALL.iter().position(|listed| *listed == tag);
        assert_eq!(tag_named("Miner"), Some(Tag::Miner));
        assert_eq!(json_of(Tag::Miner), json!("Miner"));
        assert_eq!(at(Tag::Miner), at(Tag::Losecon).map(|place| place + 1));
        assert_eq!(Tag::ALL.last(), Some(&Tag::Token));
    }
}

mod r5680002_a_resource_that_never_rolls {
    use super::*;

    const P1: PlayerId = PlayerId::P1;

    /// The fixture Resources and a Rare one that never rolls.
    fn register() {
        setup_catalog();
        let mut defs = resources_catalog(registered_catalog().clone());
        let water = still_water();
        defs.insert(water.id.clone(), water);
        register_catalog(defs);
    }

    fn still_water() -> CardDef {
        spell_def(
            STILL_WATER_INDEX,
            json!({
                "id": STILL_WATER,
                "name": "Fixture Still Water",
                "tags": ["Resource", "Token"],
                "rarity": "Token",
                "printedRarity": "Rare",
                "token": true,
                "cost": 0,
                "resource": {
                    "rarity": "Rare",
                    "base": { "sellMin": 7, "sellMax": 7, "buy": 7 },
                    "radiant": { "sellMin": 14, "sellMax": 14, "buy": 14 },
                    "rolls": false,
                },
            }),
        )
    }

    fn board(seed: &str) -> Scenario {
        register();
        scenario(json!({ "seed": seed, "active": "p1", "p1": { "library": ["fx-2", "fx-3"] } }))
    }

    #[test]
    fn r5680002_rolls_false_reads_and_writes_and_absent_it_rolls() {
        let water = still_water();
        let resource = water.resource.expect("a Resource");
        assert_eq!(resource.rolls, Some(false));
        assert!(!resource.rolls());
        assert_eq!(json_of(resource)["rolls"], json!(false));
        let plain: ResourceDef = json_as(json!({
            "rarity": "Rare",
            "base": { "sellMin": 1, "sellMax": 3, "buy": 3 },
            "radiant": { "sellMin": 2, "sellMax": 6, "buy": 6 },
        }));
        assert_eq!(plain.rolls, None);
        assert!(plain.rolls());
        assert!(json_of(plain).get("rolls").is_none(), "absent, it writes nothing");
    }

    #[test]
    fn r5680002_no_roll_over_all_resources_gives_it_nor_does_the_marketplace_list_it() {
        let s = board("r5680002-rolls");
        let ids = resource_def_ids();
        assert!(!ids.contains(&STILL_WATER.to_string()));
        for (id, _) in RESOURCES {
            assert!(ids.contains(&id.to_string()), "{id} still rolls");
        }
        let mut rng = Rng::new("r5680002-rolls", 0);
        let rolled: IndexSet<String> = (0..ROLLS)
            .filter_map(|_| roll_resource(s.state(), &mut rng, None))
            .collect();
        assert!(!rolled.contains(STILL_WATER));
        assert!(
            rolled.contains(RARE),
            "the Rare that rolls still comes: {rolled:?}"
        );
    }

    #[test]
    fn r5680002_a_pool_that_names_it_still_gains_it() {
        let s = board("r5680002-pool");
        let mut state = s.state().clone();
        let pool = vec![STILL_WATER.to_string()];
        let mut rng = Rng::new("r5680002-pool", 0);
        assert_eq!(
            roll_resource(&state, &mut rng, Some(pool.as_slice())).as_deref(),
            Some(STILL_WATER)
        );
        run_effect(
            &mut state,
            gain_resources(json_as(json!({ "count": 1, "pool": pool }))),
            P1,
        );
        let gained: Vec<&str> = state.players[P1]
            .hand
            .iter()
            .map(|card| card.def_id.as_str())
            .collect();
        assert!(gained.contains(&STILL_WATER), "{gained:?}");
    }

    /// R5680002: the Ice Miners' table, worst to best: Water 75, Heavy Water 25.
    #[test]
    fn r5680002_the_ice_miner_odds_run_water_then_heavy_water_and_add_to_100() {
        let table: Vec<(&str, i32)> = ICE_MINER_ODDS
            .iter()
            .map(|entry| (entry.def_id, entry.percent))
            .collect();
        assert_eq!(
            table,
            vec![(WATER, WATER_PERCENT), (HEAVY_WATER, HEAVY_WATER_PERCENT)]
        );
        assert_eq!(table.iter().map(|(_, percent)| percent).sum::<i32>(), ODDS_TOTAL);
    }

    /// R5680002: an Ice Miner's roll gives only the two Waters, about 3 in 4 Water with no luck; a positive
    /// net luck keeps Heavy Water, a negative one Water.
    #[test]
    fn r5680002_an_ice_miner_rolls_water_or_heavy_water_by_its_luck() {
        let mut rng = Rng::new("r5680002-ice", 0);
        let plain: Vec<String> = (0..ROLLS).map(|_| roll_ice_miner(&mut rng, 0)).collect();
        assert!(plain.iter().all(|id| id == WATER || id == HEAVY_WATER));
        let waters = plain.iter().filter(|id| *id == WATER).count();
        let percent = i32::try_from(waters * 100 / ROLLS).unwrap_or_default();
        assert!((percent - WATER_PERCENT).abs() <= ODDS_SLACK, "{percent}% Water");
        let lucky = (0..ROLLS)
            .filter(|_| roll_ice_miner(&mut rng, LUCK) == HEAVY_WATER)
            .count();
        let unlucky = (0..ROLLS)
            .filter(|_| roll_ice_miner(&mut rng, -LUCK) == WATER)
            .count();
        assert!(lucky > ROLLS * 9 / 10, "{lucky} Heavy Waters at Lucky {LUCK}");
        assert!(unlucky > ROLLS * 9 / 10, "{unlucky} Waters at Unlucky {LUCK}");
    }
}
