//! Heroic's Mighty terms (R5865400, R5865401, R7759000), Unlucky outcomes (R5865402, R8907000) and kept options
//! (R5865403) on `vg-heroic-` fixtures.

use jackioh_engine::effects;
use jackioh_engine::heroic::{
    HeroicMemory, MIGHTY, granted_by, has_option, heroic_modes, heroic_option_effects, keywords_by_option,
    optional_mighty, rolled_only_mighty, spells,
};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::unlucky::{note_failed_roll, unlucky_count};

use crate::rules::fixtures::harness::{both, live, setup_catalog};

/// (4) 2/12 Heroic Unit, Mighty Tribute `TRIBUTE` (Radiant `RADIANT_TRIBUTE`), as Catherine #44.
const TRIBUTER: &str = "vg-heroic-tributer";
/// (4) Heroic Unit, Mighty Discard your hand, its Cry adding a `NOTE`, as Viola #54.
const DISCARDER: &str = "vg-heroic-discarder";
/// (4) Heroic Unit, Mighty after `UNLUCKY_NEED` Unlucky outcomes in hand (Radiant 1), as Miho #38.
const GAMBLER: &str = "vg-heroic-gambler";
/// (4) Heroic Unit, Mighty after a "MOUSE" play in hand (Radiant: either player's), as Yates #69.
const SPELLER: &str = "vg-heroic-speller";
/// (2) embiggen (5) Heroic Unit: "charge" grants Charge, "power" an Activate, "blast" hits the enemy hero.
const GRANTER: &str = "vg-heroic-granter";
/// (0) 1/1 Unit to tribute.
const FODDER: &str = "vg-heroic-fodder";
/// (0) Spell the Discarder's Cry adds.
const NOTE: &str = "vg-heroic-note";
/// (0) Spells reporting one coin kept tails, or heads.
const TAILS: &str = "vg-heroic-tails";
const HEADS: &str = "vg-heroic-heads";
/// (0) Spell whose chance roll failed (R8907000).
const FAILS: &str = "vg-heroic-fails";
/// (0) Spells named "Mouse Squeak" and "Plain Card".
const MOUSE: &str = "vg-heroic-mouse";
const PLAIN: &str = "vg-heroic-plain";
/// (0) Spell "Wordy" whose name and Radiant text spell `LETTERS` together, and whose base text does not
/// (R7759000).
const WORDY: &str = "vg-heroic-wordy";
const WORDY_TEXT: &str = "Draw a card.";
const WORDY_RADIANT_TEXT: &str = "Muse.";

const PRICE: i32 = 4;
const GRANTER_PRICE: i32 = 2;
const GRANTER_MIGHTY: i32 = 5;
const MANA: i32 = 10;
const TRIBUTE: i32 = 3;
const RADIANT_TRIBUTE: i32 = 1;
const UNLUCKY_NEED: i32 = 2;
const RADIANT_UNLUCKY_NEED: i32 = 1;
const LETTERS: &str = "MOUSE";
const OPTIONS: [&str; 3] = ["one", "two", "four"];
const GRANTS: [&str; 3] = ["charge", "power", "blast"];
const BLAST: i32 = 3;

fn option_hit(option: &str) -> i32 {
    match option {
        "one" => 1,
        "two" => 2,
        _ => 4,
    }
}

// Fixtures

fn def(index: u32, id: &str, name: &str, type_: &str, cost: Value) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": 2, "health": 12, "keywords": [], "text": id })
    } else {
        json!({ "keywords": [], "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": name,
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": cost,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn defs() -> Vec<CardDef> {
    vec![
        def(5865400, TRIBUTER, "Tributer", "Unit", json!(PRICE)),
        def(5865401, DISCARDER, "Discarder", "Unit", json!(PRICE)),
        def(5865402, GAMBLER, "Gambler", "Unit", json!(PRICE)),
        def(5865403, SPELLER, "Speller", "Unit", json!(PRICE)),
        def(
            5865404,
            GRANTER,
            "Granter",
            "Unit",
            json!({ "base": GRANTER_PRICE, "embiggen": GRANTER_MIGHTY }),
        ),
        def(5865405, FODDER, "Fodder", "Unit", json!(0)),
        def(5865406, NOTE, "Note", "Spell", json!(0)),
        def(5865407, TAILS, "Tails", "Spell", json!(0)),
        def(5865408, HEADS, "Heads", "Spell", json!(0)),
        def(8907000, FAILS, "Fails", "Spell", json!(0)),
        def(5865409, MOUSE, "Mouse Squeak", "Spell", json!(0)),
        def(5865410, PLAIN, "Plain Card", "Spell", json!(0)),
        worded(
            def(7759000, WORDY, "Wordy", "Spell", json!(0)),
            WORDY_TEXT,
            WORDY_RADIANT_TEXT,
        ),
    ]
}

/// `def` with its faces' texts.
fn worded(mut def: CardDef, base: &str, radiant: &str) -> CardDef {
    def.base.text = base.to_string();
    def.radiant.text = radiant.to_string();
    def
}

fn hit_enemy_hero(amount: i32) -> Effect {
    effects::damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": amount })))
}

/// A Heroic face with `terms`: its options hit the enemy hero, `more` first.
fn heroic(terms: Value, more: fn() -> Vec<Effect>) -> Script {
    Script {
        modes: vec![heroic_modes(&OPTIONS)],
        static_flags: Some(json_as(json!({ "mighty": terms }))),
        cry: Some(hook(move |ctx| {
            let mut out = more();
            out.extend(heroic_option_effects(ctx, &OPTIONS, |option| {
                vec![hit_enemy_hero(option_hit(option))]
            }));
            out
        })),
        ..Script::default()
    }
}

fn faces(base: Value, radiant: Value) -> CardScripts {
    CardScripts {
        base: heroic(base, Vec::new),
        radiant: heroic(radiant, Vec::new),
    }
}

fn granter() -> Script {
    Script {
        modes: vec![heroic_modes(&GRANTS)],
        conditional_keywords: Some(keywords_by_option(vec![("charge", vec![Keyword::Charge])])),
        activations: vec![ActivationDecl {
            id: "power".into(),
            label: "power".into(),
            uses: ActivationUses::Count(1),
            cost: None,
            targets: vec![],
            modes: vec![],
            can_activate: None,
            has: Some(granted_by("power")),
            run: hook(|_ctx| vec![hit_enemy_hero(1)]),
        }],
        cry: Some(hook(|ctx| {
            heroic_option_effects(ctx, &GRANTS, |option| match option {
                "blast" => vec![hit_enemy_hero(BLAST)],
                _ => Vec::new(),
            })
        })),
        ..Script::default()
    }
}

fn reporting(face: i32) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![effects::report_rolls(
                RollKind::Coin,
                ROLL_COIN_SIDES,
                vec![RollResult {
                    faces: vec![face],
                    kept: 0,
                }],
            )]
        })),
        ..Script::default()
    }
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in defs() {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut merged: IndexMap<String, CardScripts> = registered_scripts().clone();
    merged.insert(
        TRIBUTER.into(),
        faces(
            json!({ "tribute": TRIBUTE }),
            json!({ "tribute": RADIANT_TRIBUTE }),
        ),
    );
    merged.insert(
        DISCARDER.into(),
        both(heroic(json!({ "discardHand": true }), || {
            vec![effects::add_to_hand(json_as(json!({ "defId": NOTE })))]
        })),
    );
    merged.insert(
        GAMBLER.into(),
        faces(
            json!({ "unlucky": UNLUCKY_NEED }),
            json!({ "unlucky": RADIANT_UNLUCKY_NEED }),
        ),
    );
    merged.insert(
        SPELLER.into(),
        faces(
            json!({ "letters": LETTERS }),
            json!({ "letters": LETTERS, "eitherPlayer": true }),
        ),
    );
    merged.insert(GRANTER.into(), both(granter()));
    merged.insert(TAILS.into(), both(reporting(ROLL_TAILS)));
    merged.insert(HEADS.into(), both(reporting(ROLL_HEADS)));
    merged.insert(
        FAILS.into(),
        both(Script {
            cry: Some(hook(|_ctx| vec![note_failed_roll()])),
            ..Script::default()
        }),
    );
    for plain in [FODDER, NOTE, MOUSE, PLAIN, WORDY] {
        merged.insert(plain.into(), both(Script::default()));
    }
    register_scripts(merged);
}

/// `active`'s main phase, both seats with `MANA` mana.
fn board(seed: &str, active: &str, p1: Value, p2: Value) -> Scenario {
    register();
    let mut sides = [p1, p2];
    for side in &mut sides {
        side["mana"] = json!(MANA);
        side["library"] = json!([]);
    }
    let [p1, p2] = sides;
    let mut s = scenario(json!({ "seed": seed, "active": active, "p1": p1, "p2": p2 }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn in_hand(s: &Scenario, player: PlayerId, def_id: &str) -> String {
    s.hand(player)
        .iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .expect("in hand")
}

fn play_of(s: &mut Scenario, player: PlayerId, def_id: &str) {
    let id = in_hand(s, player, def_id);
    s.play(id.as_str(), json!({}));
}

/// Each listed play's embiggen choice, modes and Tributes.
fn listed(s: &Scenario, id: &str) -> Vec<(bool, Vec<String>, usize)> {
    plays_in(s.state(), P1, id)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::Play {
                embiggen,
                modes,
                tributes,
                ..
            } => Some((
                embiggen == Some(true),
                modes.unwrap_or_default(),
                tributes.map_or(0, |tributes| tributes.len()),
            )),
            _ => None,
        })
        .collect()
}

fn offers_mighty(s: &Scenario, id: &str) -> bool {
    listed(s, id).iter().any(|(mighty, _, _)| *mighty)
}

fn hits(s: &Scenario) -> Vec<i32> {
    let hero = format!("hero-{P2}");
    s.events()
        .iter()
        .filter_map(|event| match event {
            GameEvent::Damage {
                target_id, amount, ..
            } if *target_id == hero => Some(*amount),
            _ => None,
        })
        .collect()
}

fn every_hit() -> Vec<i32> {
    OPTIONS.iter().map(|option| option_hit(option)).collect()
}

fn field_ids(s: &Scenario, player: PlayerId) -> Vec<String> {
    s.state().players[player]
        .units
        .iter()
        .flatten()
        .filter_map(|pile| pile.first())
        .map(|card| card.id.clone())
        .collect()
}

fn heroic_view_of(s: &Scenario, id: &str) -> Option<HeroicView> {
    match s.view(P1).you.hand {
        HandView::Cards(cards) => cards
            .into_iter()
            .find(|card| card.instance_id == id)
            .and_then(|card| card.heroic),
        _ => None,
    }
}

fn unlucky_events(s: &Scenario) -> Vec<(PlayerId, i32)> {
    s.events()
        .iter()
        .filter_map(|event| match event {
            GameEvent::Unlucky { player, count, .. } => Some((*player, *count)),
            _ => None,
        })
        .collect()
}

mod r5865400_mighty_premiums {
    use super::*;

    /// R5865400: Mighty Tribute 3 lists only with three Units to tribute, at the normal mana price.
    #[test]
    fn r5865400_a_tribute_premium_lists_only_when_payable() {
        let s = board(
            "r5865400-short",
            "p1",
            json!({ "hand": [TRIBUTER], "field": [FODDER, FODDER] }),
            json!({}),
        );
        let id = in_hand(&s, P1, TRIBUTER);
        assert!(!offers_mighty(&s, &id), "two Units cannot pay Tribute 3");
        let s = board(
            "r5865400-paid",
            "p1",
            json!({ "hand": [TRIBUTER], "field": [FODDER, FODDER, FODDER] }),
            json!({}),
        );
        let id = in_hand(&s, P1, TRIBUTER);
        let plays = listed(&s, &id);
        assert!(plays.contains(&(true, vec![MIGHTY.to_string()], TRIBUTE as usize)));
        assert!(plays.iter().all(|(mighty, _, paid)| *mighty == (*paid > 0)));
    }

    #[test]
    fn r5865400_a_mighty_tribute_play_pays_the_units_and_runs_every_option() {
        let mut s = board(
            "r5865400-play",
            "p1",
            json!({ "hand": [TRIBUTER], "field": [FODDER, FODDER, FODDER] }),
            json!({}),
        );
        let id = in_hand(&s, P1, TRIBUTER);
        let fodder = field_ids(&s, P1);
        s.expect_refused(|s| s.play(id.as_str(), json!({ "embiggen": true, "modes": [MIGHTY] })));
        s.play(
            id.as_str(),
            json!({ "embiggen": true, "modes": [MIGHTY], "tributes": fodder }),
        );
        assert_eq!(hits(&s), every_hit());
        assert_eq!(s.state().players[P1].mana.current, MANA - PRICE);
        assert_eq!(field_ids(&s, P1), vec![id]);
    }

    /// R5865400: the Radiant face's premium is its own, Tribute 1.
    #[test]
    fn r5865400_the_radiant_face_asks_its_own_tribute() {
        let s = board(
            "r5865400-radiant",
            "p1",
            json!({ "hand": [{ "def": TRIBUTER, "radiant": true }], "field": [FODDER] }),
            json!({}),
        );
        let id = in_hand(&s, P1, TRIBUTER);
        assert!(listed(&s, &id).contains(&(true, vec![MIGHTY.to_string()], RADIANT_TRIBUTE as usize)));
        let view = heroic_view_of(&s, &id).expect("a Heroic view");
        assert_eq!(view.tribute, Some(RADIANT_TRIBUTE));
    }

    /// R5865400: the hand goes at step 2, before the Cry, so what the Cry adds stays.
    #[test]
    fn r5865400_a_discard_premium_empties_the_hand_before_the_text() {
        let mut s = board(
            "r5865400-discard",
            "p1",
            json!({ "hand": [DISCARDER, FODDER, PLAIN] }),
            json!({}),
        );
        let id = in_hand(&s, P1, DISCARDER);
        let view = heroic_view_of(&s, &id).expect("a Heroic view");
        assert_eq!(view.discards_hand, Some(true));
        s.play(id.as_str(), json!({ "embiggen": true, "modes": [MIGHTY] }));
        assert_eq!(s.count("discarded"), 2);
        let hand: Vec<String> = s.hand(P1).into_iter().map(|card| card.def_id).collect();
        assert_eq!(hand, vec![NOTE.to_string()]);
        assert_eq!(hits(&s), every_hit());
    }

    #[test]
    fn r5865400_a_normal_play_discards_nothing() {
        let mut s = board(
            "r5865400-normal",
            "p1",
            json!({ "hand": [DISCARDER, FODDER] }),
            json!({}),
        );
        let id = in_hand(&s, P1, DISCARDER);
        s.play(id.as_str(), json!({ "modes": ["two"] }));
        assert_eq!(s.count("discarded"), 0);
        assert_eq!(hits(&s), vec![option_hit("two")]);
    }
}

mod r5865401_mighty_unlocks {
    use super::*;

    #[test]
    fn r5865401_unlucky_outcomes_in_hand_open_the_mighty_play_at_the_normal_price() {
        let mut s = board(
            "r5865401-unlucky",
            "p1",
            json!({ "hand": [GAMBLER, TAILS, TAILS, HEADS] }),
            json!({}),
        );
        let id = in_hand(&s, P1, GAMBLER);
        assert!(!offers_mighty(&s, &id));
        s.expect_refused(|s| s.play(id.as_str(), json!({ "embiggen": true, "modes": [MIGHTY] })));
        play_of(&mut s, P1, HEADS);
        play_of(&mut s, P1, TAILS);
        let view = heroic_view_of(&s, &id).expect("a Heroic view");
        assert_eq!(
            (view.unlucky, view.unlucky_needed, view.unlocked),
            (Some(1), Some(UNLUCKY_NEED), None)
        );
        assert!(!offers_mighty(&s, &id));
        play_of(&mut s, P1, TAILS);
        assert_eq!(heroic_view_of(&s, &id).and_then(|view| view.unlocked), Some(true));
        assert!(offers_mighty(&s, &id));
        s.play(id.as_str(), json!({ "embiggen": true, "modes": [MIGHTY] }));
        assert_eq!(hits(&s), every_hit());
        assert_eq!(s.state().players[P1].mana.current, MANA - PRICE);
        assert_eq!(
            live(s.state(), id.as_str())
                .heroic
                .and_then(|memory| memory.unlucky),
            None
        );
    }

    /// R5865401: the Radiant face opens after 1; the count is the card's, kept only while it is in hand.
    #[test]
    fn r5865401_the_radiant_face_needs_one_and_leaving_the_hand_forgets_the_count() {
        let mut s = board(
            "r5865401-radiant",
            "p1",
            json!({ "hand": [{ "def": GAMBLER, "radiant": true }, TAILS] }),
            json!({}),
        );
        let id = in_hand(&s, P1, GAMBLER);
        play_of(&mut s, P1, TAILS);
        assert!(offers_mighty(&s, &id));
        let mut card = live(s.state(), id.as_str());
        let mut state = s.state().clone();
        remove_from_any_zone(&mut state, &mut card);
        assert_eq!(card.heroic, None);
    }

    /// R5865401, R7782008: the Mighty mark an added card carries is a hand card's, so leaving the hand
    /// (a Trade's shuffle into the library, #8245's fuzz seed 4034) forgets it with the count.
    #[test]
    fn r5865401_leaving_the_hand_forgets_a_mighty_mark() {
        let s = board("r5865401-mark", "p1", json!({ "hand": [GAMBLER] }), json!({}));
        let id = in_hand(&s, P1, GAMBLER);
        let mut card = live(s.state(), id.as_str());
        card.heroic = Some(HeroicMemory {
            unlucky: Some(1),
            mighty: Some(true),
            ..HeroicMemory::default()
        });
        let mut state = s.state().clone();
        state.players[P1].hand.retain(|held| held.id != id);
        state.players[P1].hand.push(card.clone());
        remove_from_any_zone(&mut state, &mut card);
        assert_eq!(card.heroic, None);
    }

    /// R7782008 (handicapped fuzz seed 4034): the Mighty mark is a hand card's, so a marked card leaving the
    /// hand (a Trade into the deck) keeps none, and its Mighty play is shut again where it lands.
    #[test]
    fn r7782008_the_mighty_mark_ends_with_the_hand_stay() {
        let s = board("r7782008-mark", "p1", json!({ "hand": [GAMBLER] }), json!({}));
        let id = in_hand(&s, P1, GAMBLER);
        let mut state = s.state().clone();
        let marked = find_instance_mut(&mut state, &id).expect("the Gambler");
        marked.heroic = Some(jackioh_engine::heroic::HeroicMemory {
            mighty: Some(true),
            ..Default::default()
        });
        let mut card = marked.clone();
        assert!(jackioh_engine::heroic::mighty_open(&state, &card));
        remove_from_any_zone(&mut state, &mut card);
        assert_eq!(card.heroic, None);
    }

    #[test]
    fn r5865401_a_play_spelling_the_letters_opens_the_mighty_play() {
        assert!(spells("Mouse Squeak", LETTERS));
        assert!(!spells("Plain Card", LETTERS));
        let mut s = board(
            "r5865401-letters",
            "p1",
            json!({ "hand": [SPELLER, PLAIN, MOUSE] }),
            json!({}),
        );
        let id = in_hand(&s, P1, SPELLER);
        assert_eq!(
            heroic_view_of(&s, &id).and_then(|view| view.letters),
            Some(LETTERS.to_string())
        );
        play_of(&mut s, P1, PLAIN);
        assert!(!offers_mighty(&s, &id));
        play_of(&mut s, P1, MOUSE);
        assert!(offers_mighty(&s, &id));
        s.play(id.as_str(), json!({ "embiggen": true, "modes": [MIGHTY] }));
        assert_eq!(hits(&s), every_hit());
        assert_eq!(s.state().players[P1].mana.current, MANA - PRICE);
    }

    /// R7759000: the letters are read in the played card's name and played face's text together: "Wordy"
    /// with "Draw a card." spells nothing, "Wordy" with "Muse." spells them all.
    #[test]
    fn r7759000_the_letters_are_read_in_the_name_and_the_played_faces_text_together() {
        assert!(!spells(&format!("Wordy {WORDY_TEXT}"), LETTERS));
        assert!(
            !spells(WORDY_RADIANT_TEXT, LETTERS) && spells(&format!("Wordy {WORDY_RADIANT_TEXT}"), LETTERS)
        );
        let mut s = board(
            "r7759000-text",
            "p1",
            json!({ "hand": [SPELLER, WORDY, { "def": WORDY, "radiant": true }] }),
            json!({}),
        );
        let id = in_hand(&s, P1, SPELLER);
        let base = s
            .hand(P1)
            .iter()
            .find(|card| card.def_id == WORDY && !card.radiant)
            .map(|card| card.id.clone())
            .expect("the base Wordy in hand");
        s.play(base.as_str(), json!({}));
        assert!(!offers_mighty(&s, &id));
        play_of(&mut s, P1, WORDY);
        assert!(offers_mighty(&s, &id));
    }

    /// R5865401: the opponent's play opens only the Radiant face ("you or your opponent").
    #[test]
    fn r5865401_an_opponents_play_opens_only_the_radiant_face() {
        let mut s = board(
            "r5865401-either",
            "p2",
            json!({ "hand": [SPELLER, { "def": SPELLER, "radiant": true }] }),
            json!({ "hand": [MOUSE] }),
        );
        play_of(&mut s, P2, MOUSE);
        let spelled: Vec<(bool, bool)> = s
            .hand(P1)
            .iter()
            .map(|card| {
                let spelled = card.heroic.as_ref().and_then(|memory| memory.spelled) == Some(true);
                (card.radiant, spelled)
            })
            .collect();
        assert_eq!(spelled, vec![(false, false), (true, true)]);
    }
}

mod r8513000_forced_mighty {
    use super::*;

    /// The refusal of a normal play once the Mighty play is the only one.
    const FORCED: &str = "is played Mighty now";

    /// `listed`, one of each (a play is listed once per zone).
    fn kinds(s: &Scenario, id: &str) -> Vec<(bool, Vec<String>, usize)> {
        let mut out: Vec<(bool, Vec<String>, usize)> = Vec::new();
        for play in listed(s, id) {
            if !out.contains(&play) {
                out.push(play);
            }
        }
        out
    }

    /// Only the Mighty play listed.
    fn only_mighty(s: &Scenario, id: &str) -> bool {
        kinds(s, id) == vec![(true, vec![MIGHTY.to_string()], 0)]
    }

    /// Both a normal and a Mighty play listed.
    fn both_plays(s: &Scenario, id: &str) -> bool {
        let plays = listed(s, id);
        plays.iter().any(|(mighty, _, _)| *mighty) && plays.iter().any(|(mighty, _, _)| !*mighty)
    }

    /// A normal play declaring one option is refused, `embiggen` false or omitted.
    fn refuses_normal(s: &mut Scenario, id: &str) {
        s.expect_refused_with(|s| s.play(id, json!({ "modes": ["two"] })), FORCED);
        s.expect_refused_with(
            |s| s.play(id, json!({ "embiggen": false, "modes": ["two"] })),
            FORCED,
        );
    }

    /// `id` in P1's hand marked Mighty (`forced` as given) with both prices (0), as Call to Chaos's entry 1.
    fn mark(s: &mut Scenario, id: &str, forced: bool) {
        let card = find_instance_mut(s.state_mut(), id).expect("in hand");
        card.heroic = Some(HeroicMemory {
            mighty: Some(true),
            forced: forced.then_some(true),
            ..HeroicMemory::default()
        });
        card.cost_override = Some(0);
        card.embiggen_cost_override = Some(0);
    }

    #[test]
    fn r8513000_met_unlucky_and_letters_terms_list_only_the_mighty_play() {
        let mut s = board(
            "r8513000-unlucky",
            "p1",
            json!({ "hand": [GAMBLER, TAILS, TAILS] }),
            json!({}),
        );
        let id = in_hand(&s, P1, GAMBLER);
        let normal: Vec<(bool, Vec<String>, usize)> = OPTIONS
            .iter()
            .map(|option| (false, vec![option.to_string()], 0))
            .collect();
        assert_eq!(kinds(&s, &id), normal, "shut: the normal plays alone, as before");
        play_of(&mut s, P1, TAILS);
        play_of(&mut s, P1, TAILS);
        assert!(only_mighty(&s, &id), "met: {:?}", kinds(&s, &id));
        refuses_normal(&mut s, &id);
        s.play(id.as_str(), json!({ "embiggen": true, "modes": [MIGHTY] }));
        assert_eq!(hits(&s), every_hit());
        assert_eq!(s.state().players[P1].mana.current, MANA - PRICE);

        let mut s = board(
            "r8513000-letters",
            "p1",
            json!({ "hand": [SPELLER, MOUSE] }),
            json!({}),
        );
        let id = in_hand(&s, P1, SPELLER);
        assert_eq!(kinds(&s, &id), normal);
        play_of(&mut s, P1, MOUSE);
        assert!(only_mighty(&s, &id), "spelled: {:?}", kinds(&s, &id));
        refuses_normal(&mut s, &id);
        s.play(id.as_str(), json!({ "embiggen": true, "modes": [MIGHTY] }));
        assert_eq!(hits(&s), every_hit());
    }

    #[test]
    fn r8513000_a_forced_mark_asking_no_premium_lists_only_the_mighty_play() {
        let mut s = board(
            "r8513000-mark",
            "p1",
            json!({ "hand": [GRANTER, GAMBLER] }),
            json!({}),
        );
        for def_id in [GRANTER, GAMBLER] {
            let id = in_hand(&s, P1, def_id);
            mark(&mut s, &id, true);
            assert!(only_mighty(&s, &id), "{def_id}: {:?}", kinds(&s, &id));
            refuses_normal(&mut s, &id);
        }
        let id = in_hand(&s, P1, GRANTER);
        s.play(id.as_str(), json!({ "embiggen": true, "modes": [MIGHTY] }));
        assert_eq!(s.state().players[P1].mana.current, MANA, "both prices (0)");
        assert_eq!(hits(&s), vec![BLAST]);
    }

    #[test]
    fn r8513000_a_mark_without_forced_keeps_the_choice() {
        let mut s = board("r8513000-unforced", "p1", json!({ "hand": [GRANTER] }), json!({}));
        let id = in_hand(&s, P1, GRANTER);
        mark(&mut s, &id, false);
        assert!(both_plays(&s, &id), "{:?}", listed(&s, &id));
        s.play(id.as_str(), json!({ "modes": ["blast"] }));
        assert_eq!(hits(&s), vec![BLAST]);
    }

    #[test]
    fn r8513000_tribute_discard_and_mana_premiums_still_offer_both_plays() {
        let mut s = board(
            "r8513000-premiums",
            "p1",
            json!({ "hand": [TRIBUTER, DISCARDER, GRANTER, FODDER], "field": [FODDER, FODDER, FODDER] }),
            json!({}),
        );
        for def_id in [TRIBUTER, DISCARDER, GRANTER] {
            let id = in_hand(&s, P1, def_id);
            assert!(both_plays(&s, &id), "{def_id}: {:?}", listed(&s, &id));
        }
        // A forced mark leaves a Tribute or a discarded hand a premium all the same.
        for def_id in [TRIBUTER, DISCARDER] {
            let id = in_hand(&s, P1, def_id);
            mark(&mut s, &id, true);
            assert!(both_plays(&s, &id), "marked {def_id}: {:?}", listed(&s, &id));
        }
        let id = in_hand(&s, P1, DISCARDER);
        s.play(id.as_str(), json!({ "modes": ["two"] }));
        assert_eq!(hits(&s), vec![option_hit("two")]);
    }

    /// R767000: the scripts kept for the versions before #8513 mark their terms `optional`, so met terms
    /// only open the Mighty play there.
    #[test]
    fn r8513000_the_kept_scripts_flag_keeps_the_choice() {
        let mut s = board(
            "r8513000-kept",
            "p1",
            json!({ "hand": [GAMBLER, TAILS, TAILS] }),
            json!({}),
        );
        let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
        scripts.insert(
            GAMBLER.into(),
            optional_mighty(faces(
                json!({ "unlucky": UNLUCKY_NEED }),
                json!({ "unlucky": RADIANT_UNLUCKY_NEED }),
            )),
        );
        register_scripts(scripts);
        let id = in_hand(&s, P1, GAMBLER);
        play_of(&mut s, P1, TAILS);
        play_of(&mut s, P1, TAILS);
        assert!(both_plays(&s, &id), "{:?}", listed(&s, &id));
        s.play(id.as_str(), json!({ "modes": ["two"] }));
        assert_eq!(hits(&s), vec![option_hit("two")]);
    }
}

mod r5865402_unlucky_outcomes {
    use super::*;

    #[test]
    fn r5865402_a_coin_kept_tails_is_counted_and_cued_heads_is_not() {
        let mut s = board(
            "r5865402-coin",
            "p1",
            json!({ "hand": [TAILS, HEADS, TAILS, GAMBLER] }),
            json!({}),
        );
        play_of(&mut s, P1, HEADS);
        assert_eq!(unlucky_count(s.state(), P1), 0);
        play_of(&mut s, P1, TAILS);
        play_of(&mut s, P1, TAILS);
        assert_eq!(unlucky_count(s.state(), P1), 2);
        assert_eq!(unlucky_events(&s), vec![(P1, 1), (P1, 2)]);
        assert_eq!(unlucky_count(s.state(), P2), 0);
    }

    /// R5865402 (D14): a game where no card counts Unlucky outcomes keeps no count and sends no cue.
    #[test]
    fn r5865402_a_game_without_a_counting_card_counts_nothing() {
        let mut s = board("r5865402-off", "p1", json!({ "hand": [TAILS] }), json!({}));
        play_of(&mut s, P1, TAILS);
        assert_eq!(s.state().players[P1].unlucky, None);
        assert!(unlucky_events(&s).is_empty());
    }

    /// R5865402: a crit roll that drew and missed is one; a crit is none.
    #[test]
    fn r5865402_a_missed_crit_roll_is_an_unlucky_outcome() {
        let s = board(
            "r5865402-crit",
            "p1",
            json!({ "hand": [GAMBLER], "field": [FODDER] }),
            json!({ "field": [FODDER] }),
        );
        let source = field_ids(&s, P1)[0].clone();
        let target = field_ids(&s, P2)[0].clone();
        let mut misses = 0;
        let mut crits = 0;
        for cursor in 0..40 {
            let mut state = s.state().clone();
            state.rng_cursor = cursor;
            jackioh_engine::state::find_instance_mut(&mut state, &source)
                .expect("the source")
                .granted_keywords
                .push(Keyword::Crit { n: 50 });
            let source_card = live(&state, source.as_str());
            let instance = live(&state, target.as_str());
            let mut events: Vec<GameEvent> = Vec::new();
            let mut rng = Rng::new(&state.seed.clone(), state.rng_cursor);
            {
                let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
                jackioh_engine::damage::deal_damage(
                    &mut sink,
                    jackioh_engine::damage::DamageArgs {
                        source: Some(source_card),
                        target: jackioh_engine::damage::DamageTarget::Unit { instance },
                        amount: 1,
                        flags: None,
                    },
                );
            }
            let crit = events
                .iter()
                .any(|event| matches!(event, GameEvent::Damage { crit: Some(true), .. }));
            let counted = unlucky_count(&state, P1);
            assert_eq!(counted, i32::from(!crit), "cursor {cursor}");
            if crit {
                crits += 1;
            } else {
                misses += 1;
            }
        }
        assert!(misses > 0 && crits > 0);
    }
}

mod r5865403_options_kept {
    use super::*;

    fn granter_board(seed: &str) -> (Scenario, String) {
        let s = board(seed, "p1", json!({ "hand": [GRANTER] }), json!({}));
        let id = in_hand(&s, P1, GRANTER);
        (s, id)
    }

    fn cues(s: &Scenario) -> Vec<(String, Option<bool>)> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::HeroicOption { option, mighty, .. } => Some((option.clone(), *mighty)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn r5865403_a_declared_option_is_kept_and_grants_only_its_own() {
        let (mut s, id) = granter_board("r5865403-one");
        s.play(id.as_str(), json!({ "modes": ["power"] }));
        let card = live(s.state(), id.as_str());
        assert!(has_option(&card, "power") && !has_option(&card, "charge"));
        assert_eq!(cues(&s), vec![("power".to_string(), None)]);
        assert_eq!(s.activations_of(id.as_str()).len(), 1);
        assert!(!s.stats(id.as_str()).keywords.contains(&Keyword::Charge));
        let unit = s
            .view(P1)
            .you
            .units
            .into_iter()
            .flatten()
            .next()
            .expect("on the field");
        let view = unit.heroic.expect("its options");
        assert_eq!(view.options, Some(vec!["power".to_string()]));
        assert!(hits(&s).is_empty());
    }

    #[test]
    fn r5865403_a_mighty_play_keeps_every_option_each_cued_in_order() {
        let (mut s, id) = granter_board("r5865403-mighty");
        s.play(id.as_str(), json!({ "embiggen": true, "modes": [MIGHTY] }));
        let want: Vec<(String, Option<bool>)> = GRANTS
            .iter()
            .map(|option| (option.to_string(), Some(true)))
            .collect();
        assert_eq!(cues(&s), want);
        assert!(s.stats(id.as_str()).keywords.contains(&Keyword::Charge));
        assert_eq!(s.activations_of(id.as_str()).len(), 1);
        assert_eq!(hits(&s), vec![BLAST]);
        assert_eq!(s.state().players[P1].mana.current, MANA - GRANTER_MIGHTY);
    }

    /// R5865403, R78: the options are the stay's; a card back in hand has none.
    #[test]
    fn r5865403_leaving_the_field_clears_the_options() {
        let (mut s, id) = granter_board("r5865403-reset");
        s.play(id.as_str(), json!({ "modes": ["charge"] }));
        let mut card = live(s.state(), id.as_str());
        reset_instance(&mut card);
        assert!(!has_option(&card, "charge"));
        assert_eq!(card.heroic, None);
    }
}

mod r8907000_failed_rolls {
    use super::*;

    fn in_hand_count(s: &Scenario) -> i32 {
        let memory = s.card(GAMBLER).heroic.as_ref();
        memory.and_then(|memory| memory.unlucky).unwrap_or(0)
    }

    #[test]
    fn r8907000_a_failed_roll_counts_once_and_is_cued() {
        let mut s = board(
            "r8907000-on",
            "p1",
            json!({ "hand": [GAMBLER, FAILS, TAILS] }),
            json!({}),
        );
        play_of(&mut s, P1, FAILS);
        assert_eq!(in_hand_count(&s), 1);
        play_of(&mut s, P1, TAILS);
        assert_eq!(in_hand_count(&s), 2, "beside the coins");
        assert_eq!(unlucky_events(&s), vec![(P1, 1), (P1, 2)]);
        let source = s.events().iter().find_map(|event| match event {
            GameEvent::Unlucky { def_id, .. } => Some(def_id.clone()),
            _ => None,
        });
        assert_eq!(
            source.as_deref(),
            Some(FAILS),
            "the cue names the card that rolled"
        );
        assert_eq!(unlucky_count(s.state(), P2), 0);
    }

    #[test]
    fn r8907000_a_game_without_a_counting_card_counts_no_failed_roll() {
        let mut s = board("r8907000-off", "p1", json!({ "hand": [FAILS] }), json!({}));
        play_of(&mut s, P1, FAILS);
        assert_eq!(s.state().players[P1].unlucky, None);
        assert!(unlucky_events(&s).is_empty());
    }

    /// R767000: the count a tails left standing does not open the failed rolls' gate.
    #[test]
    fn r8907000_rolled_only_terms_count_coins_but_no_failed_roll() {
        let mut s = board(
            "r8907000-kept",
            "p1",
            json!({ "hand": [GAMBLER, TAILS, FAILS] }),
            json!({}),
        );
        let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
        scripts.insert(
            GAMBLER.into(),
            rolled_only_mighty(faces(
                json!({ "unlucky": UNLUCKY_NEED }),
                json!({ "unlucky": RADIANT_UNLUCKY_NEED }),
            )),
        );
        register_scripts(scripts);
        play_of(&mut s, P1, TAILS);
        play_of(&mut s, P1, FAILS);
        assert_eq!(in_hand_count(&s), 1);
        assert_eq!(unlucky_events(&s), vec![(P1, 1)]);
    }
}
