//! Issue #9965's rules, on made-up entries: real ones with other rules.

use jackioh_engine::effects::lasting::{Lasting, LastingTo};
use jackioh_engine::skirmish::fighters_of;
use jackioh_engine::wire::{AttackHealth, KeywordKind, PlayerId};
use serde_json::{Value, json};

use super::combat::Warband;
use super::content::{BgRule, BgTribe, BgTrigger};
use super::glue::Lasts;
use super::human_felinor_tests::{CAT, STEVEN, fielded, fight_of};
use super::rules::{Source, fielded_of, shows};
use super::testing::{Lobby, botted};
use super::{BgAction, BgGain, BgGainTo, BgPhase, BgStanding};
use crate::config::BG_SELL_PRICE;

const TUG: &str = "bg-salvage-tug";
const SCARAB: &str = "bg-jewelosco-scarab";
const WHELP: &str = "bg-a-wee-whelp";
/// A Human and Felinor.
const COSPLAYER: &str = "bg-cosplayer";
/// Of every tribe.
const TOTEM: &str = "bg-tatches-the-totem";
const TRAP: &str = "bg-explosive-trap";
const FIELD_SPELL: &str = "bg-suppressive-aura";

fn stats(attack: i32, health: i32) -> AttackHealth {
    AttackHealth { attack, health }
}

fn rules(rules: Value) -> Vec<BgRule> {
    serde_json::from_value(rules).expect("rules")
}

/// `id` with these rules alone on both its faces.
fn says(lobby: &mut Lobby, id: &str, on_it: Value) {
    let unit = lobby.content.units.get_mut(id).expect("a Unit");
    unit.rules = rules(on_it);
    unit.radiant_rules = None;
}

/// "Give your `tribe`s +1/+1."
fn all(tribe: &str) -> Value {
    json!([{ "type": "buff", "to": { "who": "board", "filter": { "tribe": tribe } }, "attack": 1, "health": 1 }])
}

/// `effects` as a tavern spell on `target`.
fn cast(lobby: &mut Lobby, target: Option<u32>, effects: Value) {
    let spell = lobby.content.spells.values_mut().next().expect("a spell");
    spell.rules = rules(json!([{ "on": "cast", "effects": effects }]));
    let source = Source::Spell(spell.id.clone());
    lobby
        .with(|table| table.run(0, &source, BgTrigger::Cast, target, None))
        .expect("cast");
}

/// The rest of the shop, its warbands built and fought.
fn close(lobby: &mut Lobby) {
    lobby.end();
    assert_eq!(lobby.state.phase, BgPhase::Combat);
}

/// One that hits for `attack` and never falls.
fn wall(attack: i32) -> Warband {
    let mut wall = fielded(&[STEVEN]);
    wall.units[0].stats = Some(stats(attack, 900));
    wall
}

#[test]
fn a_reborn_unit_keeps_its_id() {
    let fought = fight_of("reborn", fielded(&[CAT]), wall(9));
    let units = |board| fighters_of(board, PlayerId::P1);
    let first = units(&fought.boards[0])[0].id.clone();
    let mut later = fought.boards.iter().flat_map(units);
    let back = later.find(|unit| unit.reborn_spent == Some(true));
    assert_eq!(back.expect("it is Reborn").id, first);
}

#[test]
fn r9965004_a_unit_given_starship_piece_is_fleet_and_flies_again_in_the_ship() {
    let mut lobby = Lobby::new("given", 2);
    let steven = lobby.field(0, STEVEN, 1);
    for lane in 2..4 {
        lobby.field(0, TUG, lane);
    }
    let fleet = |lobby: &Lobby| fielded_of(&lobby.content, lobby.seat(0), BgTribe::Fleet);
    let ship = |lobby: &mut Lobby| {
        let ours = lobby.with(|table| table.field(0).warband);
        fight_of("given", ours, wall(99)).ship()
    };
    assert_eq!(
        (fleet(&lobby), ship(&mut lobby)),
        (2, None),
        "two pieces are too few"
    );
    let given = json!([{
        "type": "buff", "to": { "who": "target" }, "attack": 1, "health": 1,
        "keywords": [{ "kind": "Starship Piece" }],
    }]);
    cast(&mut lobby, Some(steven), given);
    assert!(shows(
        &lobby.content,
        lobby.card(0, steven),
        KeywordKind::StarshipPiece
    ));
    assert_eq!(fleet(&lobby), 3);
    // Half of the Tugs' 2/2s and of Steven's own 4/2, with what each Tug that fell before gave.
    let (attack, health) = ship(&mut lobby).expect("three pieces launch");
    assert!(attack >= 4 && health >= 3, "{attack}/{health}");
}

#[test]
fn r9965003_a_unit_eats_from_the_shop_and_gains_what_it_ate() {
    let mut lobby = Lobby::new("eats", 2);
    says(
        &mut lobby,
        WHELP,
        json!([
            { "on": "shopEnd", "effects": [{ "type": "eatInShop" }] },
            { "on": "ate", "when": [{ "type": "event", "filter": { "tribe": "Beast" } }], "effects": all("Beast") },
        ]),
    );
    let whelp = lobby.field(0, WHELP, 1);
    let scarab = lobby.field(0, SCARAB, 2);
    let (own, other) = (lobby.stats(0, whelp), lobby.stats(0, scarab));
    // One is kept for the next shop, so the other is the meal.
    lobby.with(|table| {
        for card in std::mem::take(&mut table.seat_mut(0).shop.units) {
            table.give_back(&card);
        }
    });
    let (kept, meal) = (lobby.show(0, STEVEN), lobby.show(0, "bg-boulder-fist-ogre"));
    lobby.seat_mut(0).shop.units[0].kept = Some(0);
    lobby.with(|table| table.fire(0, BgTrigger::ShopEnd, None));
    let shown: Vec<u32> = lobby.seat(0).shop.units.iter().map(|card| card.uid).collect();
    assert_eq!(shown, [kept], "{meal} is eaten");
    // The Ogre is a 4/5, and the eater is a Beast that hears its own meal.
    assert_eq!(lobby.stats(0, whelp), (own.0 + 5, own.1 + 6));
    assert_eq!(lobby.stats(0, scarab), (other.0 + 1, other.1 + 1));
    let before = lobby.stats(0, whelp);
    lobby.with(|table| table.fire(0, BgTrigger::ShopEnd, None));
    assert_eq!(lobby.stats(0, whelp), before, "nothing left to eat");

    // A spell's target eats; a Unit that ate another of the board was heard as well.
    lobby.show(0, STEVEN);
    cast(&mut lobby, Some(scarab), json!([{ "type": "eatInShop" }]));
    let after = lobby.stats(0, scarab);
    assert_eq!(after, (other.0 + 1 + 4 + 1, other.1 + 1 + 2 + 1));
    let cube = lobby.field(0, "bg-carnivorous-cube", 3);
    lobby
        .with(|table| table.run(0, &Source::Unit(cube), BgTrigger::Cry, Some(scarab), None))
        .expect("eaten");
    assert_eq!(lobby.stats(0, whelp), (before.0 + 2, before.1 + 2));
}

#[test]
fn a_trap_played_is_heard_once_a_shop() {
    let mut lobby = Lobby::new("trap", 2);
    says(
        &mut lobby,
        STEVEN,
        json!([{ "on": "trapSet", "once": "shop", "effects": all("Human") }]),
    );
    let steven = lobby.field(0, STEVEN, 1);
    let own = lobby.stats(0, steven);
    let up = |n: i32| (own.0 + n, own.1 + n);
    lobby.seat_mut(0).tier = 6;
    for (id, slot, gained) in [(FIELD_SPELL, 1, 0), (TRAP, 2, 1), ("bg-pocket-peptides", 3, 1)] {
        let card = lobby.give(0, id);
        lobby.play(0, card, slot, None);
        assert_eq!(lobby.stats(0, steven), up(gained), "{id}");
    }
    lobby.next_shop();
    let card = lobby.give(0, TRAP);
    lobby.play(0, card, 2, None);
    assert_eq!(lobby.stats(0, steven), up(2), "a new shop");
}

#[test]
fn a_sale_is_heard_by_the_others_with_the_tribe_of_what_was_sold() {
    let mut lobby = Lobby::new("sold", 2);
    says(
        &mut lobby,
        CAT,
        json!([{
            "on": "friendSold", "when": [{ "type": "event", "filter": { "tribe": "Felinor" } }], "effects": all("Felinor"),
        }]),
    );
    let cat = lobby.field(0, CAT, 1);
    let own = lobby.stats(0, cat);
    let mut sold = 0;
    for (id, lane, felinor) in [(STEVEN, 2, 0), (COSPLAYER, 3, 1), (TOTEM, 4, 1)] {
        let uid = lobby.field(0, id, lane);
        let gold = lobby.seat(0).gold;
        lobby.act(0, BgAction::Sell { uid });
        sold += felinor;
        assert_eq!(lobby.stats(0, cat), (own.0 + sold, own.1 + sold), "{id}");
        assert_eq!(lobby.seat(0).gold, gold + BG_SELL_PRICE);
    }
    let in_hand = lobby.give(0, "bg-felinor-forager");
    lobby.act(0, BgAction::Sell { uid: in_hand });
    assert_eq!(lobby.stats(0, cat), (own.0 + 3, own.1 + 3), "from the hand too");
    let twin = lobby.field(0, CAT, 2);
    lobby.act(0, BgAction::Sell { uid: cat });
    assert_eq!(lobby.card(0, twin).attack, 1, "and not itself, only its twin");
}

#[test]
fn r9965005_a_unit_of_two_tribes_has_a_standing_gain_of_both_once() {
    let mut lobby = Lobby::new("trick", 2);
    let units = [COSPLAYER, STEVEN, CAT, WHELP, TOTEM];
    let uids: Vec<u32> = (1..)
        .zip(units)
        .map(|(lane, id)| lobby.field(0, id, lane))
        .collect();
    let had = |lobby: &Lobby| uids.iter().map(|uid| lobby.stats(0, *uid).0).collect::<Vec<_>>();
    let mut own = had(&lobby);
    let trick = json!([{ "type": "standingAs", "to": { "who": "target" }, "attack": 1, "health": 1 }]);
    for (target, gained) in [(0, [1, 1, 1, 0, 1]), (3, [0, 0, 0, 1, 1]), (4, [1; 5])] {
        cast(&mut lobby, Some(uids[target]), trick.clone());
        for (own, gained) in own.iter_mut().zip(gained) {
            *own += gained;
        }
        assert_eq!(had(&lobby), own, "cast on {}", units[target]);
    }
    // One of no tribe has nothing to give it to.
    let sunny = lobby.with(|table| {
        let card = table.take(0, "bg-chosen-by-the-sun");
        if let Some(old) = table.seat_mut(0).board[0].replace(card) {
            table.give_back(&old);
        }
        table.seat(0).board[0].as_ref().map(|card| card.uid)
    });
    let standing: Vec<BgStanding> = lobby.seat(0).standing.clone();
    cast(&mut lobby, sunny, trick);
    assert_eq!(lobby.seat(0).standing, standing);
}

#[test]
fn r9965002_the_starship_has_what_it_gained_over_its_pieces() {
    let ours = |gained: Option<AttackHealth>| {
        let mut ours = fielded(&[TUG, TUG, TUG]);
        ours.starship_gained = gained;
        fight_of("ship", ours, wall(99)).ship().expect("launched")
    };
    let bare = ours(None);
    assert_eq!(ours(Some(stats(3, 5))), (bare.0 + 3, bare.1 + 5));
    // From the shop, for good.
    let mut lobby = Lobby::new("ship", 2);
    lobby.field(0, TUG, 1);
    let grow = json!([{ "type": "growStarship", "attack": 1, "health": 2 }]);
    cast(&mut lobby, None, grow.clone());
    cast(&mut lobby, None, grow);
    lobby.next_shop();
    assert_eq!(
        super::bg_view(&lobby.state, &lobby.content, 0).own.starship,
        stats(2, 4)
    );
    let warband = lobby.with(|table| table.field(0).warband);
    assert_eq!(warband.starship_gained, Some(stats(2, 4)));
}

#[test]
fn r9965000_a_fights_gains_are_paid_to_its_own_units_the_fallen_and_the_sleeping_too() {
    let mut lobby = Lobby::new("paid", 2);
    let steven = lobby.field(0, STEVEN, 1);
    let asleep = lobby.field(0, "bg-knife-juggler", 2);
    let cat = lobby.field(0, CAT, 3);
    let in_hand = lobby.give(0, STEVEN);
    super::rules::card_mut(lobby.seat_mut(0), asleep)
        .expect("there")
        .dormant = 3;
    let had = |lobby: &Lobby| [steven, asleep, cat, in_hand].map(|uid| lobby.stats(0, uid));
    let own = had(&lobby);
    close(&mut lobby);
    let fight = lobby.state.fights.first_mut().expect("a fight");
    let side = usize::from(fight.pair.a != 0);
    let gain = |to, attack, health| BgGain {
        to,
        gained: stats(attack, health),
    };
    fight.gains[side] = vec![
        gain(
            BgGainTo::Tribe {
                tribe: BgTribe::Human,
            },
            1,
            2,
        ),
        gain(BgGainTo::Unit { place: 3 }, 4, 0),
        gain(BgGainTo::Starship, 2, 2),
    ];
    lobby.end();
    let up = |at: usize, attack, health| (own[at].0 + attack, own[at].1 + health);
    assert_eq!(had(&lobby), [up(0, 1, 2), up(1, 1, 2), up(2, 4, 0), own[3]]);
    assert_eq!(lobby.seat(0).starship, stats(2, 2));
    assert_eq!(lobby.seat(1).starship, stats(0, 0));
}

#[test]
fn r9965000_r9965001_a_fight_tells_which_units_gained_and_drops_what_it_made() {
    let mut board = fight_of("lasts", fielded(&[STEVEN, CAT]), wall(1)).boards[0].clone();
    let ids: Vec<String> = fighters_of(&board, PlayerId::P1)
        .iter()
        .map(|unit| unit.id.clone())
        .collect();
    let mut lasts = Lasts::default();
    lasts.begin(&[vec![(1, ids[0].clone()), (2, ids[1].clone())], Vec::new()]);
    let kept = |player, to| Lasting {
        player,
        to,
        gained: stats(1, 1),
    };
    let unit = |id: &str| LastingTo::Unit {
        instance_id: id.into(),
    };
    board.skirmish.as_mut().expect("a skirmish").lasting = vec![
        kept(PlayerId::P1, unit(&ids[1])),
        // Nobody the board sent in.
        kept(PlayerId::P1, unit("made")),
        kept(PlayerId::P2, LastingTo::Kin { name: "Beast".into() }),
        kept(PlayerId::P2, LastingTo::Starship),
    ];
    lasts.watch(&board);
    let gained = |to| BgGain {
        to,
        gained: stats(1, 1),
    };
    assert_eq!(
        lasts.done(),
        [
            vec![gained(BgGainTo::Unit { place: 2 })],
            vec![
                gained(BgGainTo::Tribe {
                    tribe: BgTribe::Beast
                }),
                gained(BgGainTo::Starship)
            ],
        ]
    );
}

#[test]
fn r9965001_a_ghosts_side_keeps_nothing() {
    let mut lobby = Lobby::new("ghost", 3);
    close(&mut lobby);
    let mut fights = lobby.state.fights.iter_mut();
    let fight = fights.find(|fight| fight.pair.ghost).expect("a ghost of three");
    let pair = fight.pair;
    fight.gains = [stats(1, 1), stats(2, 2)].map(|gained| {
        vec![BgGain {
            to: BgGainTo::Starship,
            gained,
        }]
    });
    lobby.end();
    let ship = |seat| lobby.seat(seat).starship;
    assert_eq!((ship(pair.a), ship(pair.b)), (stats(1, 1), stats(0, 0)));
}

/// Every new rule on the board of every bot: each shop ends, and so does the game.
#[test]
fn bots_play_whole_games_with_every_rule_of_it() {
    let mut lobby = botted("glue", 8);
    let sold = json!({ "on": "friendSold", "once": "shop", "effects": all("Human") });
    says(
        &mut lobby,
        STEVEN,
        json!([sold, { "on": "trapSet", "effects": all("Human") }]),
    );
    says(
        &mut lobby,
        WHELP,
        json!([
            { "on": "shopEnd", "effects": [{ "type": "eatInShop", "n": 2 }] },
            { "on": "ate", "effects": [{ "type": "eatInShop" }] },
        ]),
    );
    says(
        &mut lobby,
        "bg-more-padding",
        json!([
            { "on": "cry", "effects": [{ "type": "growStarship", "attack": 1, "health": 1 }] },
            { "on": "cry", "target": {}, "effects": [
                { "type": "standingAs", "to": { "who": "target" }, "attack": 1, "health": 1 },
                { "type": "buff", "to": { "who": "target" }, "keywords": [{ "kind": "Starship Piece" }] },
            ] },
        ]),
    );
    while lobby.bot_step() {}
    assert_eq!(lobby.state.phase, BgPhase::Over);
}

/// The made-up rule is worth something to a bot, as what it does to the Units it has.
#[test]
fn r9965006_a_bot_takes_what_a_script_leaves_for_what_it_is() {
    let first = |leaves: Value| {
        let mut lobby = botted("leaves", 2);
        for seat in 0..2 {
            lobby.seat_mut(seat).hero = Some(super::testing::QUIET_HERO.into());
            lobby.seat_mut(seat).bot = Some(5);
        }
        lobby.end();
        let unit = lobby.content.units.get_mut("bg-a-wee-whelp").expect("a Unit");
        unit.leaves = serde_json::from_value(leaves).expect("effects");
        lobby.with(|table| {
            for card in std::mem::take(&mut table.seat_mut(0).shop.units) {
                table.give_back(&card);
            }
        });
        lobby.show(0, "bg-boulder-fist-ogre");
        let whelp = lobby.show(0, "bg-a-wee-whelp");
        for lane in 1..4 {
            lobby.field(0, STEVEN, lane);
        }
        let wants = super::bg_bot_action(&lobby.state, &lobby.content, 0, 5);
        wants == Some(BgAction::Buy { uid: whelp })
    };
    assert!(!first(json!([])), "a 3/2 against a 4/5");
    assert!(first(all("Human")));
}
