//! The Mighty terms #7760 adds (R7760030) on `vg-mt-` fixtures: Books played this game, a Flashback play, an
//! empty deck and always, each opening the Mighty play at the normal price, then the only play (R8513000).

use jackioh_engine::heroic::{MIGHTY, heroic_modes};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{both, setup_catalog};

/// (3) Heroic Unit, Mighty once `BOOKS` Books were played this game, as Lyra #106.
const READER: &str = "vg-mt-reader";
/// (2) Heroic Unit with Flashback, Mighty when played by Flashback, as Malene #177.
const FLASHER: &str = "vg-mt-flasher";
/// (2) Heroic Unit, Mighty while its controller's deck is empty, its Radiant face always, as The Last Hero #96.1.
const LAST: &str = "vg-mt-last";
/// (0) Spell tagged Book.
const BOOK: &str = "vg-mt-book";
/// (1) Spell with no text.
const PLAIN: &str = "vg-mt-plain";

const BOOKS: i32 = 2;
const MANA: i32 = 10;
const OPTIONS: [&str; 3] = ["one", "two", "three"];

fn def(index: u32, id: &str, type_: &str, cost: i32, keywords: Value, tags: Value) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": 2, "health": 2, "keywords": keywords, "text": id })
    } else {
        json!({ "keywords": keywords, "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (Mighty terms fixture)"),
        "set": "Core",
        "type": type_,
        "tags": tags,
        "rarity": "Common",
        "token": false,
        "cost": cost,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn heroic(terms: Value) -> Script {
    Script {
        modes: vec![heroic_modes(&OPTIONS)],
        static_flags: Some(json_as(json!({ "mighty": terms }))),
        ..Script::default()
    }
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for entry in [
        def(7760030, READER, "Unit", 3, json!([]), json!([])),
        def(
            7760031,
            FLASHER,
            "Unit",
            2,
            json!([{ "kind": "Flashback" }]),
            json!([]),
        ),
        def(7760032, LAST, "Unit", 2, json!([]), json!([])),
        def(7760033, BOOK, "Spell", 0, json!([]), json!(["Book"])),
        def(7760034, PLAIN, "Spell", 1, json!([]), json!([])),
    ] {
        catalog.insert(entry.id.clone(), entry);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(READER.to_string(), both(heroic(json!({ "books": BOOKS }))));
    scripts.insert(FLASHER.to_string(), both(heroic(json!({ "flashback": true }))));
    scripts.insert(
        LAST.to_string(),
        CardScripts {
            base: heroic(json!({ "emptyDeck": true })),
            radiant: heroic(json!({ "always": true })),
        },
    );
    scripts.insert(BOOK.to_string(), both(Script::default()));
    scripts.insert(PLAIN.to_string(), both(Script::default()));
    register_scripts(scripts);
}

fn board(p1: Value) -> Scenario {
    register();
    let mut side = p1;
    side["mana"] = json!(MANA);
    if side.get("library").is_none() {
        side["library"] = json!([PLAIN, PLAIN]);
    }
    scenario(json!({
        "seed": "vg-mt",
        "p1": side,
        "p2": { "hand": [PLAIN], "library": [PLAIN, PLAIN] },
    }))
}

fn id_of(cards: &[CardInstance], def: &str) -> String {
    cards
        .iter()
        .find(|card| card.def_id == def)
        .map(|card| card.id.clone())
        .unwrap_or_else(|| panic!("{def}"))
}

/// Whether `legalActions` lists a Mighty play of `id`.
fn mighty_listed(s: &Scenario, id: &str) -> bool {
    legal_actions(s.state(), P1).into_iter().any(|action| {
        matches!(action, ActionBody::Play { instance_id, embiggen: Some(true), .. } if instance_id == id)
    })
}

/// R7760030: Books played this game open it, at the normal price, every option running.
#[test]
fn r7760030_books_played_this_game_open_the_mighty_play() {
    let mut s = board(json!({ "hand": [READER, BOOK, BOOK] }));
    let reader = id_of(&s.hand(P1), READER);
    assert!(!mighty_listed(&s, &reader));
    for left in [1, 0] {
        let book = id_of(&s.hand(P1), BOOK);
        s.play(book.as_str(), json!({}));
        assert_eq!(
            mighty_listed(&s, &reader),
            left == 0,
            "after a Book, {left} to go"
        );
    }
    assert!(heroic_mighty(s.state(), P1, READER), "Mighty in hand (R7760010)");
    s.play(reader.as_str(), json!({ "embiggen": true, "modes": [MIGHTY] }));
    s.expect_mana(P1, MANA - 3);
    let played = find_instance(s.state(), &reader)
        .and_then(|card| card.heroic.clone())
        .expect("kept");
    assert_eq!(
        played.options.map(|kept| kept.len()),
        Some(OPTIONS.len()),
        "every option"
    );
    assert!(heroic_mighty(s.state(), P1, READER), "Mighty on the field");
}

/// R7760030: played by Flashback it is Mighty; in hand it is not.
#[test]
fn r7760030_a_flashback_play_is_mighty_and_a_hand_play_is_not() {
    let s = board(json!({ "hand": [FLASHER] }));
    assert!(!mighty_listed(&s, &id_of(&s.hand(P1), FLASHER)));
    assert!(!heroic_mighty(s.state(), P1, FLASHER), "not Mighty in hand");
    let s = board(json!({ "graveyard": [FLASHER] }));
    let flasher = id_of(&s.pile(P1, "graveyard"), FLASHER);
    assert!(mighty_listed(&s, &flasher), "its Flashback play");
}

/// R7760030: an empty deck opens it; the Radiant face is always Mighty.
#[test]
fn r7760030_an_empty_deck_opens_it_and_the_radiant_face_always() {
    let s = board(json!({ "hand": [LAST] }));
    assert!(!mighty_listed(&s, &id_of(&s.hand(P1), LAST)));
    let s = board(json!({ "hand": [LAST], "library": [] }));
    assert!(mighty_listed(&s, &id_of(&s.hand(P1), LAST)));
    assert!(heroic_mighty(s.state(), P1, LAST));
    let s = board(json!({ "hand": [{ "def": LAST, "radiant": true }] }));
    assert!(mighty_listed(&s, &id_of(&s.hand(P1), LAST)), "always");
    assert!(!heroic_mighty(s.state(), P2, LAST));
}

/// Each listed play of `id`: its embiggen choice and modes, one of each.
fn kinds(s: &Scenario, id: &str) -> Vec<(bool, Vec<String>)> {
    let mut out: Vec<(bool, Vec<String>)> = Vec::new();
    for action in legal_actions(s.state(), P1) {
        if let ActionBody::Play {
            instance_id,
            embiggen,
            modes,
            ..
        } = action
            && instance_id == id
        {
            let kind = (embiggen == Some(true), modes.unwrap_or_default());
            if !out.contains(&kind) {
                out.push(kind);
            }
        }
    }
    out
}

fn only_mighty(s: &Scenario, id: &str) -> bool {
    kinds(s, id) == vec![(true, vec![MIGHTY.to_string()])]
}

fn only_normal(s: &Scenario, id: &str) -> bool {
    let normal: Vec<(bool, Vec<String>)> = OPTIONS
        .iter()
        .map(|option| (false, vec![option.to_string()]))
        .collect();
    kinds(s, id) == normal
}

/// The refusal of a normal play once the Mighty play is the only one (R8513000).
const FORCED: &str = "is played Mighty now";

/// A normal play declaring one option is refused, `embiggen` false or omitted.
fn refuses_normal(s: &mut Scenario, id: &str) {
    s.expect_refused_with(|s| s.play(id, json!({ "modes": ["two"] })), FORCED);
    s.expect_refused_with(
        |s| s.play(id, json!({ "embiggen": false, "modes": ["two"] })),
        FORCED,
    );
}

/// R8513000: a met `books`, `emptyDeck` or `always` term leaves the Mighty play alone; shut, the normal ones.
#[test]
fn r8513000_met_books_empty_deck_and_always_terms_list_only_the_mighty_play() {
    let mut s = board(json!({ "hand": [READER, BOOK, BOOK] }));
    let reader = id_of(&s.hand(P1), READER);
    assert!(only_normal(&s, &reader), "{:?}", kinds(&s, &reader));
    for _ in 0..BOOKS {
        let book = id_of(&s.hand(P1), BOOK);
        s.play(book.as_str(), json!({}));
    }
    assert!(only_mighty(&s, &reader), "{:?}", kinds(&s, &reader));
    refuses_normal(&mut s, &reader);
    s.play(reader.as_str(), json!({ "embiggen": true, "modes": [MIGHTY] }));
    s.expect_mana(P1, MANA - 3);

    let s = board(json!({ "hand": [LAST] }));
    let last = id_of(&s.hand(P1), LAST);
    assert!(only_normal(&s, &last), "a deck left: {:?}", kinds(&s, &last));
    let mut s = board(json!({ "hand": [LAST], "library": [] }));
    let last = id_of(&s.hand(P1), LAST);
    assert!(only_mighty(&s, &last), "an empty deck: {:?}", kinds(&s, &last));
    refuses_normal(&mut s, &last);

    let mut s = board(json!({ "hand": [{ "def": LAST, "radiant": true }] }));
    let last = id_of(&s.hand(P1), LAST);
    assert!(only_mighty(&s, &last), "always: {:?}", kinds(&s, &last));
    refuses_normal(&mut s, &last);
    s.play(last.as_str(), json!({ "embiggen": true, "modes": [MIGHTY] }));
    s.expect_mana(P1, MANA - 2);
}

/// R8513000: the Flashback play from the graveyard is only Mighty; the hand play only normal.
#[test]
fn r8513000_a_flashback_play_is_only_mighty_and_a_hand_play_only_normal() {
    let mut s = board(json!({ "hand": [FLASHER] }));
    let flasher = id_of(&s.hand(P1), FLASHER);
    assert!(only_normal(&s, &flasher), "in hand: {:?}", kinds(&s, &flasher));
    s.expect_refused(|s| s.play(flasher.as_str(), json!({ "embiggen": true, "modes": [MIGHTY] })));
    let mut s = board(json!({ "graveyard": [FLASHER] }));
    let flasher = id_of(&s.pile(P1, "graveyard"), FLASHER);
    assert!(
        only_mighty(&s, &flasher),
        "its Flashback play: {:?}",
        kinds(&s, &flasher)
    );
    let mighty = legal_actions(s.state(), P1)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == flasher))
        .expect("its Flashback play");
    for normal in [Some(false), None] {
        let mut refused = mighty.clone();
        if let ActionBody::Play { embiggen, modes, .. } = &mut refused {
            *embiggen = normal;
            *modes = Some(vec!["two".to_string()]);
        }
        s.expect_refused_with(|s| s.act(refused, P1, "a normal Flashback play"), FORCED);
    }
    s.act(mighty, P1, "its Mighty Flashback play");
    let played = find_instance(s.state(), &flasher)
        .and_then(|card| card.heroic.clone())
        .and_then(|memory| memory.options)
        .expect("kept");
    assert_eq!(played.len(), OPTIONS.len(), "every option");
}
