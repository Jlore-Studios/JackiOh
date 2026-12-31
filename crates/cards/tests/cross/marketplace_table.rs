//! Stinkyscape's Marketplace table, which an older game's shop rolls from (R10343017, R767000)
//! (`config::MARKETPLACE_TABLE`; R1853001, R1881006, R2250002, R3047000,
//! R7580000, docs/stinkyscape-set.md ST3): ten lots over the three Stinkyscape sets, each pool resolving to
//! the catalog cards of the kind and weight R7580000 names, and a player's rolled offers are four different
//! cards of its lots, one copy each, no Resource.

use jackioh_cards::{card_def, register_all};
use jackioh_engine::config::{
    MARKETPLACE_AI_CARDS, MARKETPLACE_DISRUPTORS_AND_PROBES, MARKETPLACE_DRONE_CORES, MARKETPLACE_LAUNCHERS,
    MARKETPLACE_MINERS, MARKETPLACE_OFFER_STOCK, MARKETPLACE_OFFERS_PER_TURN, MARKETPLACE_STARSHIP_PIECES,
    MARKETPLACE_STINKYSCAPE_SETS, MARKETPLACE_TABLE, MARKETPLACE_WEAPONS, MarketLot, MarketPool,
};
use jackioh_engine::testkit::scenario;
use jackioh_engine::{
    CardDef, DORMANT_STARSHIP_DEF_ID, KeywordKind, PlayerId, Rng, SetName, Tag, find_def, has_keyword,
    made_by_a_rule, market_card_price, registered_catalog, roll_offers, set_is_open, set_ships, tuned_price,
};
use serde_json::json;

/// The ids a lot's pool holds, as `marketplace::pool_ids` reads it: no token or rule-only card for a
/// set or keyword lot (R1857001), only open sets' cards for an open-ids lot (R3571001).
fn pool(pool: MarketPool) -> Vec<String> {
    match pool {
        MarketPool::Ids(ids) => ids.iter().map(|id| (*id).to_string()).collect(),
        MarketPool::OpenIds(ids) => ids
            .iter()
            .filter(|id| find_def(None, id).is_some_and(|def| set_is_open(def.set)))
            .map(|id| (*id).to_string())
            .collect(),
        MarketPool::Set(set) => registered_catalog()
            .values()
            .filter(|def| def.set == set && !def.token && !made_by_a_rule(def))
            .map(|def| def.id.clone())
            .collect(),
        MarketPool::SetsKeyword { sets, keyword } => registered_catalog()
            .values()
            .filter(|def| {
                sets.contains(&def.set)
                    && !def.token
                    && !made_by_a_rule(def)
                    && has_keyword(&def.base.keywords, keyword)
            })
            .map(|def| def.id.clone())
            .collect(),
        MarketPool::Tagged { sets, tag, tokens, name } => registered_catalog()
            .values()
            .filter(|def| {
                sets.contains(&def.set)
                    && set_is_open(def.set)
                    && def.is_token() == tokens
                    && !made_by_a_rule(def)
                    && def.tags.contains(&tag)
                    && name.is_none_or(|(text, holds)| def.name.contains(text) == holds)
            })
            .map(|def| def.id.clone())
            .collect(),
    }
}

/// R3869004: the lots that named their cards by id through v0.6.2b, pinned.
const WEAPONS_V0_6_2B: [&str; 12] = [
    "stinkyscape-050",
    "stinkyscape-051",
    "stinkyscape-052",
    "stinkyscape-053",
    "stinkyscape-054",
    "stinkyscape-055",
    "stinkyscape-056",
    "stinkyscape-057",
    "stinkyscape-058",
    "stinkyscape-059",
    "stinkyscape-060",
    "stinkyscape-061",
];
const DRONE_CORES_V0_6_2B: [&str; 10] = [
    "stinkyscape-027",
    "stinkyscape-028",
    "stinkyscape-029",
    "stinkyscape-030",
    "stinkyscape-031",
    "stinkyscape-032",
    "stinkyscape-033",
    "stinkyscape-034",
    "stinkyscape-035",
    "stinkyscape-036",
];
const LAUNCHERS_V0_6_2B: [&str; 4] =
    ["stinkyscape-140", "stinkyscape-141", "stinkyscape-142", "stinkyscape-143"];

fn owned(list: &[&str]) -> Vec<String> {
    list.iter().map(|id| (*id).to_string()).collect()
}

/// A pool's Stinkyscape cards, in its order.
fn stinkyscapes(ids: Vec<String>) -> Vec<String> {
    ids.into_iter().filter(|id| card_def(id).set == SetName::Stinkyscape).collect()
}

#[test]
fn r3869004_the_tagged_lots_read_the_cards_they_named_in_the_same_order() {
    register_all();
    // R7580000 adds the later sets' after them.
    assert_eq!(stinkyscapes(pool(MARKETPLACE_WEAPONS)), owned(&WEAPONS_V0_6_2B));
    assert!(pool(MARKETPLACE_WEAPONS).starts_with(&owned(&WEAPONS_V0_6_2B)));
    assert_eq!(pool(MARKETPLACE_DRONE_CORES), owned(&DRONE_CORES_V0_6_2B));
    assert_eq!(stinkyscapes(pool(MARKETPLACE_LAUNCHERS)), owned(&LAUNCHERS_V0_6_2B));
    assert!(pool(MARKETPLACE_LAUNCHERS).starts_with(&owned(&LAUNCHERS_V0_6_2B)));
    let ai: Vec<String> = (1..=10)
        .map(|n| format!("stinkyscape-t-ai-{n:02}"))
        .chain((1..=7).map(|n| format!("stinkyscapeplus-t-ai-{n:02}")))
        .collect();
    assert_eq!(pool(MARKETPLACE_AI_CARDS), ai);
}

#[test]
fn r1881006_every_lots_pool_resolves_to_cards_the_catalog_holds_at_least_its_count() {
    register_all();
    assert_eq!(MARKETPLACE_TABLE.len(), 10, "R7580000's ten lots, no Resource (R2250002)");
    for lot in MARKETPLACE_TABLE {
        if let MarketPool::Ids(ids) | MarketPool::OpenIds(ids) = lot.pool {
            for id in ids {
                assert!(find_def(None, id).is_some(), "{id} is in the catalog");
            }
        }
        let ids = pool(lot.pool);
        assert!(
            ids.len() >= lot.count as usize,
            "{:?} holds {} cards, fewer than {}",
            lot.pool,
            ids.len(),
            lot.count
        );
        assert!(ids.iter().all(|id| card_def(id).resource.is_none()), "{:?} holds no Resource", lot.pool);
    }
}

#[test]
fn r1881006_r7580000_each_named_pool_is_the_kind_it_names() {
    register_all();
    let named = |ids: &[String], what: &str, is: &dyn Fn(&CardDef) -> bool| {
        assert!(!ids.is_empty(), "{what}: a lot holds cards");
        for id in ids {
            let def = card_def(id);
            assert!(!def.token || what.starts_with("an AI"), "{id}: {what} holds no token");
            assert!(is(&def), "{id} is {what}");
        }
    };
    let stinkyscape = |def: &CardDef| MARKETPLACE_STINKYSCAPE_SETS.contains(&def.set);
    named(&pool(MARKETPLACE_WEAPONS), "a Weapon, no Launcher", &|def| {
        stinkyscape(def) && def.tags.contains(&Tag::Weapon) && !def.name.contains("Launcher")
    });
    named(&pool(MARKETPLACE_LAUNCHERS), "a Launcher", &|def| {
        stinkyscape(def) && def.tags.contains(&Tag::Weapon) && def.name.ends_with("Launcher")
    });
    named(&pool(MARKETPLACE_STARSHIP_PIECES), "a Starship Piece", &|def| {
        stinkyscape(def) && has_keyword(&def.base.keywords, KeywordKind::StarshipPiece)
    });
    named(&pool(MARKETPLACE_MINERS), "a Miner", &|def| stinkyscape(def) && def.tags.contains(&Tag::Miner));
    named(&pool(MARKETPLACE_DRONE_CORES), "a Drone Core", &|def| def.tags.contains(&Tag::DroneCore));
    assert_eq!(
        pool(MARKETPLACE_DRONE_CORES).len(),
        // R8566018: every printed one; the hidden token Drone Core XXX is in no pool.
        registered_catalog().values().filter(|def| def.tags.contains(&Tag::DroneCore) && !def.token).count(),
        "every Drone Core"
    );
    named(&owned(MARKETPLACE_DISRUPTORS_AND_PROBES), "a Warp Disruptor or Scanning Probe", &|def| {
        def.name.starts_with("Warp Disruptor") || def.name.starts_with("Scanning Probe mk")
    });
    named(&pool(MARKETPLACE_AI_CARDS), "an AI card of Stinkyscape or Stinkyscape+", &|def| {
        matches!(def.set, SetName::Stinkyscape | SetName::StinkyscapePlus) && def.tags.contains(&Tag::Ai)
    });
    for (set, lot) in MARKETPLACE_STINKYSCAPE_SETS.iter().zip(MARKETPLACE_TABLE) {
        assert_eq!(lot.pool, MarketPool::Set(*set), "the sets' own lots come first");
        let every: Vec<String> = registered_catalog()
            .values()
            .filter(|def| def.set == *set && !def.token && !made_by_a_rule(def))
            .map(|def| def.id.clone())
            .collect();
        assert_eq!(pool(lot.pool), every, "{set:?}: every card of the set but its tokens");
    }
}

/// R7580000: the issue's lots, in order, and their weights.
const TEN_LOTS: [(MarketPool, i32); 10] = [
    (MarketPool::Set(SetName::Stinkyscape), 4),
    (MarketPool::Set(SetName::StinkyscapePlus), 4),
    (MarketPool::Set(SetName::StinkyscapePlusPlus), 1),
    (MARKETPLACE_STARSHIP_PIECES, 3),
    (MARKETPLACE_WEAPONS, 3),
    (MARKETPLACE_LAUNCHERS, 1),
    (MARKETPLACE_DRONE_CORES, 1),
    (MARKETPLACE_MINERS, 1),
    (MarketPool::Ids(MARKETPLACE_DISRUPTORS_AND_PROBES), 2),
    (MARKETPLACE_AI_CARDS, 1),
];

#[test]
fn r7580000_the_table_is_ten_lots_weighing_21_each_holding_the_cards_it_names() {
    register_all();
    let table: Vec<(MarketPool, i32)> = MARKETPLACE_TABLE.iter().map(|lot| (lot.pool, lot.count)).collect();
    assert_eq!(table, TEN_LOTS.to_vec());
    assert_eq!(MARKETPLACE_TABLE.iter().map(|lot| lot.count).sum::<i32>(), 21);

    // Each set's own lot: its cards but tokens and the Dormant Starship (R1857001).
    let sizes: Vec<usize> = MARKETPLACE_TABLE[..3].iter().map(|lot| pool(lot.pool).len()).collect();
    assert_eq!(sizes, vec![177, 166, 43]);
    // The Starship Pieces: 92 of the three sets, their base faces' keyword.
    let pieces = pool(MARKETPLACE_STARSHIP_PIECES);
    let by_set: Vec<usize> = MARKETPLACE_STINKYSCAPE_SETS
        .iter()
        .map(|set| pieces.iter().filter(|id| card_def(id).set == *set).count())
        .collect();
    assert_eq!((pieces.len(), by_set), (92, vec![45, 23, 24]));
    // The families, by id.
    let numbered = |set: &str, numbers: &[i32]| -> Vec<String> {
        numbers.iter().map(|n| format!("{set}-{n:03}")).collect()
    };
    let weapons: Vec<String> = [
        numbered("stinkyscape", &(50..=61).collect::<Vec<_>>()),
        numbered("stinkyscapeplus", &[8, 9, 10, 143, 144, 145, 146, 147, 148]),
        numbered("stinkyscapeplusplus", &[1, 2, 3]),
    ]
    .concat();
    assert_eq!(pool(MARKETPLACE_WEAPONS), weapons, "24 Weapons, no Launcher");
    let launchers =
        [numbered("stinkyscape", &[140, 141, 142, 143]), numbered("stinkyscapeplusplus", &[4, 5, 6])]
            .concat();
    assert_eq!(pool(MARKETPLACE_LAUNCHERS), launchers, "7 Launchers");
    let drone_cores = numbered("stinkyscape", &(27..=36).collect::<Vec<_>>());
    assert_eq!(pool(MARKETPLACE_DRONE_CORES), drone_cores, "10 Drone Cores");
    let miners = [
        numbered("stinkyscape", &[62, 63, 64, 65, 66]),
        numbered("stinkyscapeplusplus", &[13, 14, 15, 16, 17, 18]),
    ]
    .concat();
    assert_eq!(pool(MARKETPLACE_MINERS), miners, "11 Miners");
    assert_eq!(
        pool(MarketPool::Ids(MARKETPLACE_DISRUPTORS_AND_PROBES)),
        numbered("stinkyscape", &[23, 24, 166, 167]),
        "both Warp Disruptors and both Scanning Probes, one lot"
    );
    assert_eq!(pool(MARKETPLACE_AI_CARDS).len(), 17, "the AI tokens");
}

/// Every card `table`'s rolls offered `p1` over `seeds` seeds.
fn offered(table: &[MarketLot], tag: &str, seeds: i32) -> Vec<String> {
    let s = scenario(json!({ "seed": tag }));
    let mut seen: Vec<String> = Vec::new();
    for seed in 0..seeds {
        let mut rng = Rng::new(&format!("{tag}-{seed}"), 0);
        for offer in roll_offers(s.state(), &mut rng, table, PlayerId::P1) {
            if !seen.contains(&offer.def_id) {
                seen.push(offer.def_id);
            }
        }
    }
    seen
}

#[test]
fn r7580000_it_offers_stinkyscape_plus_and_plus_plus_cards_and_their_families_reach_their_lots() {
    register_all();
    let seen = offered(MARKETPLACE_TABLE, "r7580000-sets", 300);
    for set in [SetName::StinkyscapePlus, SetName::StinkyscapePlusPlus] {
        assert!(
            seen.iter().any(|id| {
                let def = card_def(id);
                def.set == set && !def.token
            }),
            "a card of {set:?}, no token, is offered"
        );
    }
    // An S++ Launcher, Miner and Starship Piece, each in its family's lot and offered from it.
    for (id, family) in [
        ("stinkyscapeplusplus-004", MARKETPLACE_LAUNCHERS),
        ("stinkyscapeplusplus-013", MARKETPLACE_MINERS),
        ("stinkyscapeplusplus-027", MARKETPLACE_STARSHIP_PIECES),
    ] {
        assert_eq!(card_def(id).set, SetName::StinkyscapePlusPlus);
        assert!(pool(family).contains(&id.to_string()), "{id} is in {family:?}");
        let lot = *MARKETPLACE_TABLE.iter().find(|lot| lot.pool == family).expect("the family's lot");
        assert!(offered(&[lot], id, 200).contains(&id.to_string()), "{id} is offered from its lot");
    }
}

#[test]
fn r1881006_r2250002_r3047000_a_roll_from_it_offers_four_different_cards_of_its_lots() {
    register_all();
    let s = scenario(json!({ "seed": "s21-table" }));
    let state = s.state();
    let pools: Vec<Vec<String>> = MARKETPLACE_TABLE.iter().map(|lot| pool(lot.pool)).collect();
    for seed in 0..20 {
        let mut rng = Rng::new(&format!("s21-table-{seed}"), 0);
        let offers = roll_offers(state, &mut rng, MARKETPLACE_TABLE, PlayerId::P1);
        assert_eq!(offers.len() as i32, MARKETPLACE_OFFERS_PER_TURN);
        for (at, offer) in offers.iter().enumerate() {
            assert!(pools.iter().any(|ids| ids.contains(&offer.def_id)), "{} is in a lot", offer.def_id);
            assert!(offers[..at].iter().all(|before| before.def_id != offer.def_id), "the offers differ");
            assert_eq!(offer.stock, MARKETPLACE_OFFER_STOCK, "{offer:?}");
            assert_eq!(offer.owner, Some(PlayerId::P1));
            assert_eq!(offer.bought[PlayerId::P1], 0);
            // R3047000, R3047002, R7580001: its price is the designer's by its printed cost, Buffed, never
            // Nerfed.
            let designer = market_card_price(&card_def(&offer.def_id), offer.radiant == Some(true));
            assert_eq!(offer.base, tuned_price(designer, offer.buffs.unwrap_or(0)), "{offer:?}");
            assert_eq!(
                offer.upgrades.as_ref().map(Vec::len),
                offer.buffs.map(|buffs| buffs as usize),
                "an Upgrade a Buff: {offer:?}"
            );
        }
    }
}

#[test]
fn r1881006_r2250002_r7580000_the_lots_weigh_their_counts() {
    let counts: Vec<i32> = MARKETPLACE_TABLE.iter().map(|lot| lot.count).collect();
    assert_eq!(counts, vec![4, 4, 1, 3, 3, 1, 1, 1, 2, 1]);
}

#[test]
fn r1857001_the_marketplace_never_offers_the_dormant_starship() {
    register_all();
    let starship = card_def(DORMANT_STARSHIP_DEF_ID);
    assert_eq!(starship.set, SetName::Stinkyscape);
    assert!(!starship.token);
    for lot in MARKETPLACE_TABLE {
        assert!(
            !pool(lot.pool).iter().any(|id| id == DORMANT_STARSHIP_DEF_ID),
            "{:?} holds no Dormant Starship",
            lot.pool
        );
    }
    let s = scenario(json!({ "seed": "r1857001-market" }));
    for seed in 0..200 {
        let mut rng = Rng::new(&format!("r1857001-market-{seed}"), 0);
        let offers = roll_offers(s.state(), &mut rng, MARKETPLACE_TABLE, PlayerId::P1);
        assert!(
            offers.iter().all(|offer| offer.def_id != DORMANT_STARSHIP_DEF_ID),
            "seed {seed} offers the Dormant Starship"
        );
    }
}

#[test]
fn r3571001_the_ai_lot_offers_stinkyscape_plus_s_seven_only_once_the_set_ships() {
    register_all();
    let lot = *MARKETPLACE_TABLE.last().expect("the AI lot is the table's last");
    assert_eq!(lot.count, 1, "R2250002: its share is unchanged");
    assert_eq!(lot.pool, MARKETPLACE_AI_CARDS, "R3869004: the AI lot reads its cards' tag");
    let ids = pool(lot.pool);
    let (stinkyscape, stinkyscape_plus) = ids.split_at(10);
    let ten: Vec<String> = (1..=10).map(|n| format!("stinkyscape-t-ai-{n:02}")).collect();
    let seven: Vec<String> = (1..=7).map(|n| format!("stinkyscapeplus-t-ai-{n:02}")).collect();
    assert_eq!(stinkyscape, ten.as_slice());
    assert_eq!(stinkyscape_plus, seven.as_slice());

    let s = scenario(json!({ "seed": "r3571001-ai-lot" }));
    let offered = |tag: &str| -> Vec<String> {
        let mut seen: Vec<String> = Vec::new();
        for seed in 0..200 {
            let mut rng = Rng::new(&format!("r3571001-{tag}-{seed}"), 0);
            for offer in roll_offers(s.state(), &mut rng, &[lot], PlayerId::P1) {
                if !seen.contains(&offer.def_id) {
                    seen.push(offer.def_id);
                }
            }
        }
        seen
    };

    // Stinkyscape+ ships, so the lot is the seventeen. The held set's ten is the engine's `rules/marketplace.rs` test.
    assert!(set_ships(SetName::StinkyscapePlus));
    assert_eq!(pool(lot.pool).len(), 17);
    let seen = offered("open");
    for id in &seven {
        assert!(seen.contains(id), "{id} is offered once the set is open");
    }
}
