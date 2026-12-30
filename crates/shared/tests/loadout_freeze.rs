//! A seat's loadout as its match freezes it (`src/loadout.rs`, SPEC §14.2; R1834002, R2655000, R2715000,
//! R2725000, R2949000, R3013002): every id `freeze_loadout` gives is in the registry, of its slot's kind and
//! owned where worn, else the kind's default. A registry of the tests' own holds the rule, not the data.

use std::collections::BTreeSet;

use jackioh_engine::EMOTE_HAND_SIZE;
use jackioh_engine::wire::emotes::PortraitId;
use jackioh_shared::cosmetics::{
    CardCosmetic, Cosmetic, CosmeticKind, CosmeticRarity, LevelAdds, OfferClause, OwnedCosmetics,
    VERSION_FULL_ART_ID, VariantLevel, registry,
};
use jackioh_shared::deck::DeckSlots;
use jackioh_shared::loadout::{
    AccountPicks, AccountSettings, CardPicks, CardProficiency, CardStamp, EMOTE_HAND_KEYS, FullArtPick,
    Loadout, LoadoutAnswer, LoadoutCall, SeatLoadout, SeatPicks, apply, freeze_loadout, freeze_stamps,
    setting_key, worn_stamps,
};
use serde_json::{Value, json};

fn entry(id: &str, kind: CosmeticKind, default: bool, starter: bool) -> Cosmetic {
    Cosmetic {
        id: id.to_owned(),
        kind,
        name: id.to_owned(),
        rarity: if default || kind.is_per_card() { CosmeticRarity::Common } else { CosmeticRarity::Epic },
        default,
        starter,
        chase: false,
        jlorious: false,
        track: None,
        track_level: None,
        card: None,
        offer: Vec::new(),
        level: None,
    }
}

/// Each kind's default, a starter and an earned item per kind, a full art, and Full art's first level
/// (R3015000).
fn test_registry() -> Vec<Cosmetic> {
    let mut cosmetics = Vec::new();
    for (kind, prefix) in [
        (CosmeticKind::Foil, "foil"),
        (CosmeticKind::Finish, "finish"),
        (CosmeticKind::Border, "border"),
        (CosmeticKind::Table, "table"),
        (CosmeticKind::Field, "field"),
        (CosmeticKind::CardBack, "card-back"),
    ] {
        cosmetics.push(entry(&format!("{prefix}-default"), kind, true, true));
        cosmetics.push(entry(&format!("{prefix}-starter"), kind, false, true));
        cosmetics.push(entry(&format!("{prefix}-earned"), kind, false, false));
    }
    cosmetics.push(Cosmetic {
        card: Some("core-001".to_owned()),
        rarity: CosmeticRarity::Epic,
        ..entry("full-art-core-001", CosmeticKind::FullArt, false, false)
    });
    cosmetics.push(Cosmetic {
        rarity: CosmeticRarity::Legendary,
        offer: vec![OfferClause {
            cards: vec!["core-001".to_owned(), "core-009".to_owned()],
            ..OfferClause::default()
        }],
        level: Some(VariantLevel {
            variant: "full-art".to_owned(),
            rank: 1,
            adds: LevelAdds::FullArt,
            default_on: Vec::new(),
        }),
        ..entry(VERSION_FULL_ART_ID, CosmeticKind::Version, false, false)
    });
    cosmetics
}

fn account(pairs: &[(CosmeticKind, &str)], full_art: bool) -> AccountPicks {
    AccountPicks {
        picks: pairs.iter().map(|(kind, id)| (setting_key(*kind).to_owned(), (*id).to_owned())).collect(),
        full_art,
        ..AccountPicks::default()
    }
}

fn cards(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

#[test]
fn r1834002_deck_then_account_then_default() {
    let registry = test_registry();
    let owned = OwnedCosmetics::default();
    let picks = account(
        &[
            (CosmeticKind::Table, "table-starter"),
            (CosmeticKind::Field, "field-starter"),
            (CosmeticKind::Foil, "foil-starter"),
        ],
        true,
    );
    let deck = DeckSlots { table: Some("table-default".to_owned()), field: None, card_back: None };
    let loadout = freeze_loadout(&registry, &owned, &picks, Some(&deck), &[], &cards(&["core-002"]));
    assert_eq!(loadout.seat.table, "table-default");
    assert_eq!(loadout.seat.field, "field-starter");
    assert_eq!(loadout.seat.card_back, "card-back-default");
    // R1953001: a card slot is its default, whatever the account's settings still hold.
    assert_eq!(loadout.seat.foil, "foil-default");
    assert_eq!(loadout.seat.finish, "finish-default");
    assert!(loadout.cards.is_empty());
    let random = freeze_loadout(&registry, &owned, &picks, None, &[], &[]);
    assert_eq!(random.seat.table, "table-starter");
    let bare = AccountPicks::of_settings(None);
    assert!(bare.full_art);
    assert_eq!(
        freeze_loadout(&registry, &owned, &bare, None, &[], &[]).seat,
        SeatLoadout::defaults_of(&registry)
    );
}

#[test]
fn r1834002_an_unknown_or_unowned_pick_freezes_as_the_default() {
    let registry = test_registry();
    let none = OwnedCosmetics::default();
    let picks = account(
        &[
            (CosmeticKind::Table, "table-earned"),
            (CosmeticKind::Field, "field-unheard-of"),
            (CosmeticKind::CardBack, "table-starter"),
            (CosmeticKind::Border, "border-earned"),
        ],
        true,
    );
    let loadout = freeze_loadout(&registry, &none, &picks, None, &[], &[]);
    assert_eq!(loadout.seat, SeatLoadout::defaults_of(&registry));
    let deck = DeckSlots { table: Some("table-earned".to_owned()), ..DeckSlots::default() };
    let starter = account(&[(CosmeticKind::Table, "table-starter")], true);
    assert_eq!(freeze_loadout(&registry, &none, &starter, Some(&deck), &[], &[]).seat.table, "table-default");
    let owned = OwnedCosmetics { cards: Vec::new(), account: vec!["table-earned".to_owned()] };
    assert_eq!(freeze_loadout(&registry, &owned, &picks, None, &[], &[]).seat.table, "table-earned");
    assert_eq!(freeze_loadout(&registry, &owned, &picks, None, &[], &[]).seat.border, "border-default");
}

/// R3335000: the test registry with, for each Starship kind, its default and one earned item.
fn starship_registry() -> Vec<Cosmetic> {
    let mut cosmetics = test_registry();
    for (kind, prefix) in [
        (CosmeticKind::StarshipHull, "starship-hull"),
        (CosmeticKind::StarshipLivery, "starship-livery"),
        (CosmeticKind::StarshipTrail, "starship-trail"),
        (CosmeticKind::StarshipPieceSkin, "starship-piece-skin"),
    ] {
        cosmetics.push(entry(&format!("{prefix}-default"), kind, true, true));
        cosmetics.push(entry(&format!("{prefix}-earned"), kind, false, false));
    }
    cosmetics
}

/// R1834002: the indexed freeze reads the same loadout the linear scans read. The wardrobe below holds
/// deck, card (foil, finish, border), starship, full-art level and stamp picks over several cards: one id
/// shared by two kinds (the table slot wears it while the foil slot falls back, which an id-only map
/// answers backwards), one unknown id and one unowned pick (both fall back to their kind's default), a
/// full-art level by id and a retired full-art id mapping through `implied_by`.
#[test]
fn freeze_index_matches_linear_scan() {
    let mut cosmetics = starship_registry();
    cosmetics.push(entry("shared-charm", CosmeticKind::Table, false, false));
    cosmetics.push(entry("shared-charm", CosmeticKind::Foil, false, false));
    let owned = OwnedCosmetics {
        cards: vec![
            CardCosmetic { card_id: "core-001".to_owned(), cosmetic_id: "foil-earned".to_owned() },
            CardCosmetic { card_id: "core-001".to_owned(), cosmetic_id: VERSION_FULL_ART_ID.to_owned() },
            CardCosmetic { card_id: "core-009".to_owned(), cosmetic_id: VERSION_FULL_ART_ID.to_owned() },
        ],
        account: vec![
            "shared-charm".to_owned(),
            "starship-hull-earned".to_owned(),
            "starship-piece-skin-earned".to_owned(),
        ],
    };
    let picks = account(
        &[
            (CosmeticKind::Table, "shared-charm"),
            (CosmeticKind::Field, "field-unheard-of"),
            (CosmeticKind::CardBack, "card-back-starter"),
            (CosmeticKind::StarshipHull, "starship-hull-earned"),
            (CosmeticKind::StarshipLivery, "starship-hull-earned"),
            (CosmeticKind::StarshipTrail, "starship-trail-earned"),
            (CosmeticKind::StarshipPieceSkin, "starship-piece-skin-earned"),
        ],
        true,
    );
    let card_picks = vec![
        CardPicks {
            card_id: "core-001".to_owned(),
            foil: Some("foil-earned".to_owned()),
            full_art: Some(FullArtPick::Id("full-art-core-001".to_owned())),
            ..CardPicks::default()
        },
        CardPicks {
            card_id: "core-002".to_owned(),
            foil: Some("shared-charm".to_owned()),
            finish: Some("finish-starter".to_owned()),
            border: Some("border-earned".to_owned()),
            ..CardPicks::default()
        },
        CardPicks {
            card_id: "core-009".to_owned(),
            border: Some("border-starter".to_owned()),
            full_art: Some(FullArtPick::Id(VERSION_FULL_ART_ID.to_owned())),
            ..CardPicks::default()
        },
        CardPicks {
            card_id: "core-003".to_owned(),
            foil: Some("foil-unheard-of".to_owned()),
            ..CardPicks::default()
        },
    ];
    let stamps = vec![
        CardStamp { card_id: "core-001".to_owned(), stamp: 2 },
        CardStamp { card_id: "core-002".to_owned(), stamp: 9 },
        CardStamp { card_id: "core-004".to_owned(), stamp: 1 },
    ];
    let deck = cards(&["core-001", "core-002", "core-009", "core-003", "core-001"]);
    // `SeatPicks::freeze` reads the shipped registry; the test registry goes in directly.
    let mut frozen = freeze_loadout(&cosmetics, &owned, &picks, None, &card_picks, &deck);
    frozen.stamps = freeze_stamps(&stamps, &deck);
    let level = |id: &str| FullArtPick::Id(id.to_owned());
    assert_eq!(
        frozen,
        Loadout {
            seat: SeatLoadout {
                table: "shared-charm".to_owned(),
                field: "field-default".to_owned(),
                card_back: "card-back-starter".to_owned(),
                foil: "foil-default".to_owned(),
                finish: "finish-default".to_owned(),
                border: "border-default".to_owned(),
                starship_hull: "starship-hull-earned".to_owned(),
                starship_livery: "starship-livery-default".to_owned(),
                starship_trail: "starship-trail-default".to_owned(),
                starship_piece_skin: "starship-piece-skin-earned".to_owned(),
            },
            cards: vec![
                CardPicks {
                    card_id: "core-001".to_owned(),
                    foil: Some("foil-earned".to_owned()),
                    full_art: Some(level(VERSION_FULL_ART_ID)),
                    ..CardPicks::default()
                },
                CardPicks {
                    card_id: "core-002".to_owned(),
                    finish: Some("finish-starter".to_owned()),
                    ..CardPicks::default()
                },
                CardPicks {
                    card_id: "core-009".to_owned(),
                    border: Some("border-starter".to_owned()),
                    full_art: Some(level(VERSION_FULL_ART_ID)),
                    ..CardPicks::default()
                },
            ],
            stamps: vec![
                CardStamp { card_id: "core-001".to_owned(), stamp: 2 },
                CardStamp { card_id: "core-002".to_owned(), stamp: 9 },
            ],
            automated: false,
            emotes: Vec::new(),
        }
    );
}

#[test]
fn r3335000_a_seat_freezes_its_owned_starship_picks_and_defaults_the_rest() {
    let registry = starship_registry();
    let owned = OwnedCosmetics {
        cards: Vec::new(),
        account: vec!["starship-hull-earned".to_owned(), "starship-trail-earned".to_owned()],
    };
    let picks = account(
        &[
            (CosmeticKind::StarshipHull, "starship-hull-earned"),
            (CosmeticKind::StarshipTrail, "starship-trail-earned"),
            (CosmeticKind::StarshipLivery, "starship-hull-earned"),
            (CosmeticKind::StarshipPieceSkin, "starship-piece-skin-earned"),
        ],
        true,
    );
    let deck = DeckSlots { table: Some("table-starter".to_owned()), ..DeckSlots::default() };
    let seat = freeze_loadout(&registry, &owned, &picks, Some(&deck), &[], &[]).seat;
    assert_eq!(seat.table, "table-starter");
    assert_eq!(seat.starship_hull, "starship-hull-earned");
    assert_eq!(seat.starship_trail, "starship-trail-earned");
    assert_eq!(seat.starship_livery, "starship-livery-default");
    assert_eq!(seat.starship_piece_skin, "starship-piece-skin-default");
    assert_eq!(seat.get(CosmeticKind::StarshipHull), "starship-hull-earned");
    let bare = freeze_loadout(&registry, &owned, &AccountPicks::of_settings(None), None, &[], &[]);
    assert_eq!(bare.seat, SeatLoadout::defaults_of(&registry));
    assert_eq!(bare.seat.starship_hull, "starship-hull-default");
}

#[test]
fn r3335000_a_loadout_frozen_before_3335_reads_starship_defaults() {
    let seat = SeatLoadout::defaults_of(registry());
    let mut old = serde_json::to_value(&seat).expect("a seat's loadout serializes");
    let fields = old.as_object_mut().expect("a seat's loadout is an object");
    for key in ["starshipHull", "starshipLivery", "starshipTrail", "starshipPieceSkin"] {
        assert!(fields.remove(key).is_some(), "{key}");
    }
    let read: SeatLoadout = serde_json::from_value(old).expect("a loadout frozen before #3335 reads");
    assert_eq!(read, seat);
    assert_eq!(read.starship_hull, "starship-hull-standard");
    assert_eq!(read.starship_livery, "starship-livery-standard");
    assert_eq!(read.starship_trail, "starship-trail-standard");
    assert_eq!(read.starship_piece_skin, "starship-piece-skin-standard");
}

/// R672: a rematch replays the deck slots a seat wore, each one picked: its playmat, backdrop and card back.
#[test]
fn r672_a_seats_deck_slots_are_its_playmat_backdrop_and_card_back_each_picked() {
    let seat = SeatLoadout {
        table: "table-mutants".to_owned(),
        field: "field-mutants".to_owned(),
        card_back: "card-back-mutants".to_owned(),
        ..SeatLoadout::defaults_of(registry())
    };
    assert_eq!(
        seat.deck_slots(),
        DeckSlots {
            table: Some("table-mutants".to_owned()),
            field: Some("field-mutants".to_owned()),
            card_back: Some("card-back-mutants".to_owned()),
        }
    );
}

#[test]
fn r1834002_per_card_only_for_owned_deck_cards() {
    let registry = test_registry();
    let owned = OwnedCosmetics {
        cards: vec![
            // R3015005: the full-art card owns Full art's first level, what its full art prints as.
            CardCosmetic { card_id: "core-001".to_owned(), cosmetic_id: VERSION_FULL_ART_ID.to_owned() },
            CardCosmetic { card_id: "core-002".to_owned(), cosmetic_id: "foil-earned".to_owned() },
        ],
        account: Vec::new(),
    };
    let picks = account(&[(CosmeticKind::Finish, "finish-starter")], true);
    let card_picks = vec![
        CardPicks {
            card_id: "core-002".to_owned(),
            foil: Some("foil-earned".to_owned()),
            ..CardPicks::default()
        },
        CardPicks {
            card_id: "core-003".to_owned(),
            foil: Some("foil-earned".to_owned()),
            ..CardPicks::default()
        },
        CardPicks {
            card_id: "core-004".to_owned(),
            finish: Some("finish-starter".to_owned()),
            ..CardPicks::default()
        },
        CardPicks {
            card_id: "core-005".to_owned(),
            finish: Some("finish-from-a-newer-client".to_owned()),
            ..CardPicks::default()
        },
        CardPicks {
            card_id: "core-009".to_owned(),
            border: Some("border-starter".to_owned()),
            ..CardPicks::default()
        },
    ];
    let deck = cards(&["core-001", "core-002", "core-002", "core-003", "core-004", "core-005"]);
    let loadout = freeze_loadout(&registry, &owned, &picks, None, &card_picks, &deck);
    assert_eq!(loadout.seat.finish, "finish-default");
    assert_eq!(
        loadout.cards,
        vec![
            CardPicks {
                card_id: "core-001".to_owned(),
                full_art: Some(FullArtPick::Id(VERSION_FULL_ART_ID.to_owned())),
                ..CardPicks::default()
            },
            CardPicks {
                card_id: "core-002".to_owned(),
                foil: Some("foil-earned".to_owned()),
                ..CardPicks::default()
            },
            CardPicks {
                card_id: "core-004".to_owned(),
                finish: Some("finish-starter".to_owned()),
                ..CardPicks::default()
            },
        ]
    );
    let off = account(&[], false);
    assert!(freeze_loadout(&registry, &owned, &off, None, &[], &deck).card("core-001").is_none());
    let on_for_the_card = vec![CardPicks {
        card_id: "core-001".to_owned(),
        full_art: Some(FullArtPick::On(true)),
        ..CardPicks::default()
    }];
    assert_eq!(
        freeze_loadout(&registry, &owned, &off, None, &on_for_the_card, &deck)
            .card("core-001")
            .and_then(|card| card.full_art.clone()),
        Some(FullArtPick::Id(VERSION_FULL_ART_ID.to_owned()))
    );
    assert!(
        freeze_loadout(&registry, &OwnedCosmetics::default(), &picks, None, &on_for_the_card, &deck)
            .card("core-001")
            .is_none()
    );
}

fn rows_on(card: &str, ids: &[&str]) -> OwnedCosmetics {
    OwnedCosmetics {
        cards: ids
            .iter()
            .map(|id| CardCosmetic { card_id: card.to_owned(), cosmetic_id: (*id).to_owned() })
            .collect(),
        account: Vec::new(),
    }
}

/// What the shipped registry freezes for Mr. Vanilla, a full-art card.
fn vanilla_frozen(
    owned: &OwnedCosmetics,
    account_on: bool,
    pick: Option<FullArtPick>,
) -> Option<FullArtPick> {
    let picks: Vec<CardPicks> = pick
        .map(|pick| CardPicks {
            card_id: "core-008".to_owned(),
            full_art: Some(pick),
            ..CardPicks::default()
        })
        .into_iter()
        .collect();
    let deck = cards(&["core-008", "core-002"]);
    freeze_loadout(registry(), owned, &account(&[], account_on), None, &picks, &deck)
        .card("core-008")
        .and_then(|card| card.full_art.clone())
}

#[test]
fn r2655000_r3015005_a_card_freezes_the_level_its_picked_tier_maps_to_when_owned() {
    use jackioh_shared::cosmetics::{VERSION_FULL_ART_ANIMATED_ID, VERSION_FULL_ART_SIGNED_ID};
    let frozen = vanilla_frozen;
    let owning = |ids: &[&str]| rows_on("core-008", ids);
    let id = |id: &str| FullArtPick::Id(id.to_owned());
    let every =
        owning(&["full-art-mr-vanilla", "full-art-mr-vanilla-animated", "full-art-mr-vanilla-signed"]);
    // An owned tier freezes as its level (R3015005): Mythic signed, Legendary animated, Epic (id or `true`)
    // the first; with the setting off the card's own pick still prints.
    assert_eq!(
        frozen(&every, false, Some(id("full-art-mr-vanilla-signed"))),
        Some(id(VERSION_FULL_ART_SIGNED_ID))
    );
    assert_eq!(
        frozen(&every, true, Some(id("full-art-mr-vanilla-animated"))),
        Some(id(VERSION_FULL_ART_ANIMATED_ID))
    );
    assert_eq!(frozen(&every, true, Some(id("full-art-mr-vanilla"))), Some(id(VERSION_FULL_ART_ID)));
    assert_eq!(frozen(&every, false, Some(FullArtPick::On(true))), Some(id(VERSION_FULL_ART_ID)));
    // With no pick the card wears Full art's first level when set, never higher; a retired Mythic owns it
    // (R3015006).
    assert_eq!(frozen(&every, true, None), Some(id(VERSION_FULL_ART_ID)));
    assert_eq!(frozen(&every, false, None), None);
    assert_eq!(frozen(&owning(&["full-art-mr-vanilla-signed"]), true, None), Some(id(VERSION_FULL_ART_ID)));
    let epic_only = owning(&["full-art-mr-vanilla"]);
    assert_eq!(
        frozen(&epic_only, true, Some(id("full-art-mr-vanilla-signed"))),
        Some(id(VERSION_FULL_ART_ID))
    );
    assert_eq!(frozen(&every, true, Some(id("full-art-gary-the-gambler-signed"))), None);
    assert_eq!(frozen(&every, true, Some(id("full-art-from-a-newer-client"))), None);
    assert_eq!(frozen(&every, true, Some(FullArtPick::On(false))), None);
    assert_eq!(frozen(&OwnedCosmetics::default(), true, Some(FullArtPick::On(true))), None);
    assert_eq!(serde_json::to_value(FullArtPick::On(true)).ok(), Some(serde_json::json!(true)));
    assert_eq!(
        serde_json::to_value(id(VERSION_FULL_ART_SIGNED_ID)).ok(),
        Some(serde_json::json!(VERSION_FULL_ART_SIGNED_ID))
    );
}

#[test]
fn r2715000_r3015005_an_owned_animated_art_freezes_as_the_default_animated_level() {
    use jackioh_shared::cosmetics::VERSION_ANIMATED_ID;
    let frozen = vanilla_frozen;
    let owning = |ids: &[&str]| rows_on("core-008", ids);
    let animated = || Some(FullArtPick::Id("animated-mr-vanilla".to_owned()));
    let level = |id: &str| Some(FullArtPick::Id(id.to_owned()));
    let both = owning(&["full-art-mr-vanilla", "animated-mr-vanilla"]);
    assert_eq!(frozen(&both, false, animated()), level(VERSION_ANIMATED_ID));
    assert_eq!(frozen(&both, true, animated()), level(VERSION_ANIMATED_ID));
    assert_eq!(frozen(&both, false, Some(FullArtPick::On(true))), level(VERSION_FULL_ART_ID));
    assert_eq!(frozen(&both, true, None), level(VERSION_FULL_ART_ID));
    let animated_only = owning(&["animated-mr-vanilla"]);
    assert_eq!(frozen(&animated_only, true, animated()), level(VERSION_ANIMATED_ID));
    assert_eq!(frozen(&animated_only, true, Some(FullArtPick::On(true))), None);
    assert_eq!(frozen(&animated_only, true, None), None);
    assert_eq!(frozen(&owning(&["full-art-mr-vanilla"]), true, animated()), None);
}

#[test]
fn r2725000_r3015005_a_loadout_freezes_one_level_and_no_augment() {
    use jackioh_shared::cosmetics::{
        AUGMENT_ANIMATED_ID, AUGMENT_SIGNATURE_ID, VERSION_ANIMATED_ID, VERSION_FULL_ART_ANIMATED_ID,
        VERSION_FULL_ART_SIGNED_ID,
    };
    // Shipped: Carnivorous Cube (Epic) is offered Full art's ladder, Speciesist (Common) is not.
    let registry = registry();
    let (cube, speciesist, vanilla) = ("core-022", "core-002", "core-008");
    let row = |card: &str, id: &str| CardCosmetic { card_id: card.to_owned(), cosmetic_id: id.to_owned() };
    let pick = |card: &str, full_art: Option<FullArtPick>, augments: &[&str]| CardPicks {
        card_id: card.to_owned(),
        full_art,
        augments: augments.iter().map(|id| (*id).to_owned()).collect(),
        ..CardPicks::default()
    };
    let level = |id: &str| Some(FullArtPick::Id(id.to_owned()));
    let version = || level(VERSION_FULL_ART_ID);
    let every_augment =
        [AUGMENT_SIGNATURE_ID, "augment-from-a-newer-client", AUGMENT_ANIMATED_ID, AUGMENT_ANIMATED_ID];
    let owned = OwnedCosmetics {
        cards: vec![
            // The version and Animated, and the levels migration 0084 wrote for them (R3015006).
            row(cube, VERSION_FULL_ART_ID),
            row(cube, AUGMENT_ANIMATED_ID),
            row(cube, VERSION_FULL_ART_ANIMATED_ID),
            row(cube, VERSION_ANIMATED_ID),
            row(speciesist, VERSION_FULL_ART_ID),
            row(speciesist, VERSION_FULL_ART_ANIMATED_ID),
            // A retired signed full art owns Full art's three levels (R3015006).
            row(vanilla, "full-art-mr-vanilla-signed"),
        ],
        account: Vec::new(),
    };
    let picks = [
        pick(cube, version(), &every_augment),
        pick(speciesist, version(), &every_augment),
        pick(vanilla, version(), &[AUGMENT_ANIMATED_ID, AUGMENT_SIGNATURE_ID]),
    ];
    let loadout = freeze_loadout(
        registry,
        &owned,
        &AccountPicks::default(),
        None,
        &picks,
        &cards(&[cube, speciesist, vanilla]),
    );
    assert_eq!(loadout.card(cube), Some(&pick(cube, level(VERSION_FULL_ART_ANIMATED_ID), &[])));
    assert_eq!(loadout.card(speciesist), None);
    assert_eq!(loadout.card(vanilla), Some(&pick(vanilla, level(VERSION_FULL_ART_SIGNED_ID), &[])));
    // A pick from before #2725 freezes as the level it maps to.
    let legacy = OwnedCosmetics {
        cards: vec![
            row(vanilla, "full-art-mr-vanilla"),
            row(vanilla, "full-art-mr-vanilla-signed"),
            row(cube, VERSION_FULL_ART_ID),
        ],
        account: Vec::new(),
    };
    let frozen = |picks: &[CardPicks]| {
        freeze_loadout(registry, &legacy, &AccountPicks::default(), None, picks, &cards(&[cube, vanilla]))
    };
    let signed = Some(FullArtPick::Id("full-art-mr-vanilla-signed".to_owned()));
    assert_eq!(
        frozen(&[pick(vanilla, signed, &[])]).card(vanilla),
        Some(&pick(vanilla, level(VERSION_FULL_ART_SIGNED_ID), &[]))
    );
    let by_setting = frozen(&[]);
    assert_eq!(by_setting.card(vanilla), Some(&pick(vanilla, version(), &[])));
    assert_eq!(by_setting.card(cube), None);
}

#[test]
fn r2949000_r3015005_every_old_pick_shape_freezes_the_level_it_maps_to() {
    use jackioh_shared::cosmetics::{
        AUGMENT_ANIMATED_ID, AUGMENT_SIGNATURE_ID, VERSION_ANIMATED_ID, VERSION_FULL_ART_ANIMATED_ID,
        VERSION_FULL_ART_SIGNED_ID,
    };
    let registry = registry();
    let (cube, vanilla) = ("core-022", "core-008");
    let row = |card: &str, id: &str| CardCosmetic { card_id: card.to_owned(), cosmetic_id: id.to_owned() };
    let pick = |card: &str, full_art: Option<FullArtPick>, augments: &[&str]| CardPicks {
        card_id: card.to_owned(),
        full_art,
        augments: augments.iter().map(|id| (*id).to_owned()).collect(),
        ..CardPicks::default()
    };
    let level = |id: &str| Some(FullArtPick::Id(id.to_owned()));
    let version = || level(VERSION_FULL_ART_ID);
    let both = [AUGMENT_ANIMATED_ID, AUGMENT_SIGNATURE_ID];
    // Version and both augments on Carnivorous Cube and Mr. Vanilla (still Epic owned), with 0084's levels
    // (R3015006).
    let owned = OwnedCosmetics {
        cards: [cube, vanilla]
            .into_iter()
            .flat_map(|card| {
                [
                    VERSION_FULL_ART_ID,
                    AUGMENT_ANIMATED_ID,
                    AUGMENT_SIGNATURE_ID,
                    VERSION_FULL_ART_ANIMATED_ID,
                    VERSION_FULL_ART_SIGNED_ID,
                    VERSION_ANIMATED_ID,
                ]
                .map(|id| row(card, id))
            })
            .chain([row(vanilla, "full-art-mr-vanilla")])
            .collect(),
        account: Vec::new(),
    };
    let frozen = |account: &AccountPicks, picks: CardPicks| {
        let card = picks.card_id.clone();
        freeze_loadout(registry, &owned, account, None, &[picks], &cards(&[&card])).card(&card).cloned()
    };
    let on = AccountPicks::default();
    // R2949000's Signature look, the version with both augments: Full art's signed level.
    assert_eq!(
        frozen(&on, pick(cube, version(), &both)),
        Some(pick(cube, level(VERSION_FULL_ART_SIGNED_ID), &[]))
    );
    assert_eq!(frozen(&on, pick(cube, version(), &[AUGMENT_SIGNATURE_ID])), Some(pick(cube, version(), &[])));
    assert_eq!(
        frozen(&on, pick(cube, Some(FullArtPick::On(false)), &both)),
        Some(pick(cube, level(VERSION_ANIMATED_ID), &[]))
    );
    assert_eq!(
        frozen(&on, pick(vanilla, None, &both)),
        Some(pick(vanilla, level(VERSION_FULL_ART_SIGNED_ID), &[]))
    );
    let off = AccountPicks { full_art: false, ..AccountPicks::default() };
    assert_eq!(
        frozen(&off, pick(vanilla, None, &both)),
        Some(pick(vanilla, level(VERSION_ANIMATED_ID), &[]))
    );
    assert_eq!(
        frozen(&on, pick(cube, level(VERSION_FULL_ART_ANIMATED_ID), &[])),
        Some(pick(cube, level(VERSION_FULL_ART_ANIMATED_ID), &[]))
    );
    assert_eq!(frozen(&on, pick(cube, level("version-sketch-full-art-signed"), &[])), None);
}

fn stamp(card: &str, stamp: i64) -> CardStamp {
    CardStamp { card_id: card.to_owned(), stamp }
}

#[test]
fn r3013002_a_stamp_is_frozen_for_a_dealt_card() {
    // R3013001: only a stamp the row's level reached is worn.
    let rows = [
        CardProficiency { card_id: "core-001".to_owned(), plays: 20, level: 2, stamp: Some(2) },
        CardProficiency { card_id: "core-002".to_owned(), plays: 3, level: 1, stamp: None },
        CardProficiency { card_id: "core-003".to_owned(), plays: 3, level: 1, stamp: Some(4) },
        CardProficiency { card_id: "core-004".to_owned(), plays: 200, level: 5, stamp: Some(5) },
    ];
    let worn = worn_stamps(&rows);
    assert_eq!(worn, vec![stamp("core-001", 2), stamp("core-004", 5)]);
    let picks = SeatPicks { stamps: worn, ..SeatPicks::default() };
    let deck: Vec<String> = ["core-001", "core-002", "core-001"].into_iter().map(str::to_owned).collect();
    let frozen = picks.freeze(None, &deck);
    assert_eq!(frozen.stamps, vec![stamp("core-001", 2)]);
    assert_eq!(frozen.stamp("core-001"), Some(&stamp("core-001", 2)));
    assert_eq!(frozen.stamp("core-004"), None);
    // A bot's seat wears none (R1454).
    assert!(SeatPicks::default().freeze(None, &deck).stamps.is_empty());
}

#[test]
fn r1834002_the_settings_hold_the_cosmetics_group_texts_and_the_full_art_switch() {
    let settings = AccountSettings {
        cosmetics: [
            ("foil", "foil-starter"),
            ("cardBack", "card-back-starter"),
            ("somethingElse", "not-a-kind"),
        ]
        .into_iter()
        .map(|(key, id)| (key.to_owned(), id.to_owned()))
        .collect(),
        full_art: Some(false),
        ..AccountSettings::default()
    };
    let picks = AccountPicks::of_settings(Some(&settings));
    assert_eq!(picks.get(CosmeticKind::Foil), Some("foil-starter"));
    assert_eq!(picks.get(CosmeticKind::CardBack), Some("card-back-starter"));
    assert_eq!(picks.get(CosmeticKind::Border), None);
    assert_eq!(picks.get(CosmeticKind::Table), None);
    assert!(!picks.full_art);
    assert_eq!(picks.picks.len(), 2, "a key no kind has is left out");
    assert_eq!(AccountPicks::of_settings(None), AccountPicks::default());
    assert!(AccountPicks::of_settings(Some(&AccountSettings::default())).full_art);
    let on = AccountSettings { full_art: Some(true), ..AccountSettings::default() };
    assert!(AccountPicks::of_settings(Some(&on)).full_art);
}

fn over_json(call: &LoadoutCall) -> LoadoutCall {
    serde_json::from_str(&serde_json::to_string(call).expect("a call serializes")).expect("a call reads back")
}

#[test]
fn r1834002_the_freeze_calls_answer_what_the_functions_they_name_answer() {
    let table = registry()
        .iter()
        .find(|cosmetic| cosmetic.kind == CosmeticKind::Table && !cosmetic.default && !cosmetic.starter)
        .expect("an earned playmat");
    let owned = OwnedCosmetics { cards: Vec::new(), account: vec![table.id.clone()] };
    let picks = SeatPicks {
        owned,
        account: AccountPicks {
            picks: [(setting_key(CosmeticKind::Table).to_owned(), table.id.clone())].into_iter().collect(),
            ..AccountPicks::default()
        },
        cards: Vec::new(),
        stamps: vec![CardStamp { card_id: "core-001".to_owned(), stamp: 3 }],
    };
    let deck: Vec<String> = ["core-001", "core-002"].into_iter().map(str::to_owned).collect();
    let call = over_json(&LoadoutCall::FreezeSeat {
        picks: Box::new(picks.clone()),
        deck: None,
        deck_cards: deck.clone(),
    });
    let LoadoutAnswer::Frozen(frozen) = apply(&call) else {
        panic!("freezeSeat answers a loadout");
    };
    assert_eq!(*frozen, picks.freeze(None, &deck));
    assert_eq!(frozen.seat.table, table.id, "the owned account pick is worn");
    assert_eq!(frozen.stamps.len(), 1);

    assert_eq!(
        apply(&over_json(&LoadoutCall::DefaultLoadout)),
        LoadoutAnswer::Frozen(Box::new(Loadout::defaults()))
    );
    assert_eq!(Loadout::defaults().seat, SeatLoadout::defaults_of(registry()));

    let settings = AccountSettings { full_art: Some(false), ..AccountSettings::default() };
    assert_eq!(
        apply(&over_json(&LoadoutCall::AccountPicks { settings: Some(settings.clone()) })),
        LoadoutAnswer::Account(AccountPicks::of_settings(Some(&settings)))
    );

    let rows = vec![CardProficiency { card_id: "core-001".to_owned(), plays: 20, level: 2, stamp: Some(2) }];
    assert_eq!(
        apply(&over_json(&LoadoutCall::WornStamps { rows: rows.clone() })),
        LoadoutAnswer::Stamps(worn_stamps(&rows))
    );
}

#[test]
fn r1834002_a_freeze_call_reads_from_bare_json() {
    let call: LoadoutCall = serde_json::from_value(json!({
        "call": "freezeSeat", "picks": {}, "deckCards": ["core-001"],
    }))
    .expect("a bare freezeSeat reads");
    let LoadoutAnswer::Frozen(frozen) = apply(&call) else {
        panic!("freezeSeat answers a loadout");
    };
    assert_eq!(frozen.seat, Loadout::defaults().seat);
    let text: Value = serde_json::to_value(LoadoutAnswer::Frozen(frozen)).expect("serializes");
    assert!(text.get("frozen").is_some_and(|loadout| loadout.get("seat").is_some()));
}

#[test]
fn r10040000_a_seat_wears_its_decks_hero_then_the_owned_favorite_then_vanilla() {
    let picks = |favorite: Option<&str>, owned: &[&str]| SeatPicks {
        owned: OwnedCosmetics {
            cards: Vec::new(),
            account: owned.iter().map(|id| (*id).to_owned()).collect(),
        },
        account: AccountPicks::of_settings(Some(&AccountSettings {
            cosmetics: favorite.map(|id| ("portrait".to_owned(), id.to_owned())).into_iter().collect(),
            ..AccountSettings::default()
        })),
        ..SeatPicks::default()
    };
    let ky = picks(Some("portrait-ky"), &["portrait-ky"]);
    assert_eq!(ky.hero(None, false), PortraitId::Ky);
    assert_eq!(ky.hero(Some("gary"), false), PortraitId::Gary);
    // Mr. Vanilla picked on the deck is a pick, not the lack of one.
    assert_eq!(ky.hero(Some("vanilla"), false), PortraitId::Vanilla);
    for none in [
        picks(None, &["portrait-ky"]),
        picks(Some("portrait-ky"), &[]),
        picks(Some("portrait-nobody"), &["portrait-nobody"]),
        picks(Some("table-marble"), &["table-marble"]),
    ] {
        assert_eq!(none.favorite(), None);
        assert_eq!(none.hero(None, false), PortraitId::Vanilla);
        assert_eq!(none.hero(Some("gary"), false), PortraitId::Gary);
    }
}

#[test]
fn r10040000_all_random_wears_the_favorite_else_the_deal() {
    let mut picks = SeatPicks::default();
    assert_eq!(picks.hero(Some("timmy"), true), PortraitId::Timmy);
    picks.account = account(&[(CosmeticKind::Portrait, "portrait-yile")], true);
    assert_eq!(picks.hero(Some("timmy"), true), PortraitId::Timmy, "not owned");
    picks.owned.account.push("portrait-yile".to_owned());
    assert_eq!(picks.hero(Some("timmy"), true), PortraitId::Yile);
    // A favorite of Mr. Vanilla, whom every account owns, is brought too.
    picks.account = account(&[(CosmeticKind::Portrait, "portrait-vanilla")], true);
    assert_eq!(picks.hero(Some("timmy"), true), PortraitId::Vanilla);
}

fn hand_picks(hand: &str, owned: &[&str]) -> SeatPicks {
    let settings = AccountSettings {
        emotes: EMOTE_HAND_KEYS
            .iter()
            .zip(hand.split_whitespace())
            .map(|(key, id)| ((*key).to_owned(), id.to_owned()))
            .collect(),
        ..AccountSettings::default()
    };
    SeatPicks {
        owned: OwnedCosmetics { cards: Vec::new(), account: cards(owned) },
        account: AccountPicks::of_settings(Some(&settings)),
        ..SeatPicks::default()
    }
}

#[test]
fn r10041000_freezes_an_owned_hand() {
    let picks = hand_picks(
        "oops greetings thanks void-stare wave sob party popcorn",
        &["emote-popcorn", "emote-void-stare"],
    );
    assert_eq!(
        picks.freeze(None, &[]).emotes,
        cards(&["greetings", "oops", "thanks", "sob", "wave", "party", "popcorn", "void-stare"])
    );
    let free = hand_picks("oops greetings thanks clap wave sob party heart", &[]);
    assert_eq!(free.freeze(None, &[]).emotes.len(), EMOTE_HAND_SIZE);
}

#[test]
fn r10041000_an_unowned_or_misshapen_hand_freezes_as_none() {
    for (hand, owned) in [
        ("oops greetings thanks void-stare wave sob party popcorn", &["emote-popcorn"][..]),
        ("oops greetings thanks clap wave sob party", &[]),
        ("oops greetings thanks threaten wave sob party heart", &[]),
        ("oops greetings thanks clap clap sob party heart", &[]),
        ("oops greetings thanks clap wave sob party unheard-of", &[]),
        ("", &[]),
    ] {
        assert!(hand_picks(hand, owned).freeze(None, &[]).emotes.is_empty(), "{hand:?}");
    }
}

#[test]
fn r10041000_a_loadout_from_before_reads_none() {
    let mut old = serde_json::to_value(Loadout::defaults()).expect("a loadout serializes");
    assert!(old.get("emotes").is_none(), "a loadout with no hand is written as it was");
    old["emotes"] = serde_json::json!(["greetings"]);
    let read: Loadout = serde_json::from_value(old.clone()).expect("a loadout reads back");
    assert_eq!(read.emotes, cards(&["greetings"]));
    // R1342: the half both seats are sent has no hand.
    assert!(old["seat"].get("emotes").is_none());
}

/// The favorites of an account that owns `owned`: each kind's pick, and the ids marked beside it.
fn favorites(
    picks: &[(CosmeticKind, &str)],
    marked: &[(CosmeticKind, &[&str])],
    owned: &[&str],
) -> SeatPicks {
    SeatPicks {
        owned: OwnedCosmetics { cards: Vec::new(), account: cards(owned) },
        account: AccountPicks::of_settings(Some(&AccountSettings {
            cosmetics: account(picks, true).picks,
            favorites: marked.iter().map(|(kind, ids)| (setting_key(*kind).to_owned(), cards(ids))).collect(),
            ..AccountSettings::default()
        })),
        ..SeatPicks::default()
    }
}

#[test]
fn r10043000_draws_one_owned_favorite_per_kind_from_the_seed() {
    let heroes = ["portrait-ky", "portrait-gary", "portrait-yile"];
    let tables = ["table-tavern", "table-felt", "table-wood"];
    let picks = favorites(
        &[(CosmeticKind::Portrait, heroes[0]), (CosmeticKind::Table, tables[1])],
        &[(CosmeticKind::Portrait, &heroes), (CosmeticKind::Table, &tables)],
        &heroes,
    );
    let drawn = |seed: &str, seat: &str| {
        let game = picks.clone().draw(seed, seat);
        (game.hero(None, false).to_string(), game.freeze(None, &[]).seat.table)
    };
    let (mut seen, mut seats_differ, mut kinds_differ) = (BTreeSet::new(), false, false);
    for n in 0..200 {
        let seed = format!("seed-{n}");
        let (hero, table) = drawn(&seed, "p1");
        assert_eq!(drawn(&seed, "p1"), (hero.clone(), table.clone()), "one seed, one pick");
        seats_differ |= drawn(&seed, "p2") != (hero.clone(), table.clone());
        let at = |list: &[&str], id: &str| list.iter().position(|one| *one == id);
        kinds_differ |= at(&heroes, &format!("portrait-{hero}")) != at(&tables, &table);
        seen.insert(hero);
        seen.insert(table);
    }
    assert_eq!(seen, ["ky", "gary", "yile"].into_iter().chain(tables).map(str::to_owned).collect());
    assert!(seats_differ && kinds_differ, "a stream of its own for each seat and kind");

    // The order they were marked in changes nothing, and a deck's own pick still wins.
    let mut turned = picks.clone();
    turned.account.favorites.values_mut().for_each(|ids| ids.reverse());
    assert_eq!(turned.draw("seed-1", "p1").account.picks, picks.clone().draw("seed-1", "p1").account.picks);
    let deck = DeckSlots { table: Some("table-marble".to_owned()), ..DeckSlots::default() };
    let game = picks.draw("seed-1", "p1");
    assert_eq!(game.hero(Some("vanilla"), false), PortraitId::Vanilla);
    assert_eq!(game.freeze(Some(&deck), &[]).seat.table, SeatLoadout::defaults_of(registry()).table);
}

#[test]
fn r10043000_a_list_without_the_pick_does_not_count() {
    let marked: &[&str] = &["table-felt", "table-wood"];
    let kind = CosmeticKind::Table;
    // An older tab, or a pack's Equip, picked something else: that is worn every game.
    let other = favorites(&[(kind, "table-tavern")], &[(kind, marked)], &[]);
    let none = favorites(&[], &[(kind, marked)], &[]);
    for n in 0..50 {
        let seed = format!("seed-{n}");
        assert_eq!(other.clone().draw(&seed, "p1"), other);
        assert_eq!(none.clone().draw(&seed, "p1"), none);
    }
    // With no pick at all the default is worn, so a list with it on counts; a hero has none to stand in.
    let unpicked = favorites(&[], &[(kind, &["table-tavern", "table-felt"])], &[]);
    let worn = |n: i32| unpicked.clone().draw(&format!("seed-{n}"), "p1").freeze(None, &[]).seat.table;
    assert_eq!((0..50).map(worn).collect::<BTreeSet<_>>().len(), 2);
    let hero = CosmeticKind::Portrait;
    let heroless = favorites(&[], &[(hero, &["portrait-vanilla", "portrait-ky"])], &["portrait-ky"]);
    assert_eq!(heroless.clone().draw("seed-1", "p1"), heroless);
}

#[test]
fn r10043000_an_unowned_favorite_is_never_drawn() {
    let kind = CosmeticKind::Portrait;
    let marked: &[&str] = &["portrait-ky", "portrait-gary", "table-felt", "portrait-nobody"];
    let one = favorites(&[(kind, "portrait-ky")], &[(kind, marked)], &["portrait-gary"]);
    let none = favorites(&[(kind, "portrait-ky")], &[(kind, marked)], &[]);
    for n in 0..50 {
        let seed = format!("seed-{n}");
        // The one left is worn, though the pick itself is gone.
        assert_eq!(one.clone().draw(&seed, "p1").hero(None, false), PortraitId::Gary);
        assert_eq!(none.clone().draw(&seed, "p1").hero(None, false), PortraitId::Vanilla);
    }
}
