//! The wide-placement rules, held for every catalog face that prints Wide (issues #9850, #10308; SPEC
//! §3.2; R9699000, R9699001, R9762000, R9762001, R10308000), found by keyword so that a new wide card is held to them,
//! sets in progress too. A card's own tests keep its own scenarios.

use jackioh_engine::effects::{SwapArgs, SwapWhat, swap};
use jackioh_engine::play_choices::{legal_zones_for, other_side_zones_for};
use jackioh_engine::resolve::{HookOptions, make_context};
use jackioh_engine::state::{ModifierExpiry, ModifierKind, PlayerModifier, SetAs};
use jackioh_engine::testkit::{
    CardInstance, CardType, EngineSink, GameEvent, Keyword, KeywordKind, PlayerId, Rng, Row, Scenario, Zone,
    json,
};
use jackioh_engine::wire::{RevealAt, ZoneRef};
use jackioh_engine::zones::{
    PlaceOnFieldOptions, ZoneSlot, is_empty, is_unit_token, place_on_field, row_size,
};
use serde_json::Value;

use super::{in_hand, scenario};

const P1: PlayerId = PlayerId::P1;
const P2: PlayerId = PlayerId::P2;
const VANILLA: &str = "core-008"; // Mr. Vanilla: a Unit with no text.
const TRAP: &str = "core-096"; // My Pawn
const FILLER: &str = "core-005"; // Stockpile: a Spell

/// The wide cards this file was written for: each face of each must be found, so the list is never empty.
const KNOWN_WIDE: [&str; 2] = ["vainglorious-071", "meditative-097-7"];

/// One face of a card that prints Wide.
struct Wide {
    id: String,
    radiant: bool,
    /// Its printed Tribute, paid before the zones are looked at.
    tribute: i32,
}

impl Wide {
    fn what(&self, giga: bool) -> String {
        let face = if self.radiant { "Radiant" } else { "base" };
        let size = if giga { "GIGA" } else { "not GIGA" };
        format!("{} ({face}, {size})", self.id)
    }
}

fn wide_faces() -> Vec<Wide> {
    jackioh_cards::register_all();
    let scripts = jackioh_cards::scripts_of();
    let mut found = Vec::new();
    for (id, def) in jackioh_cards::CATALOG.iter() {
        let Some(card) = scripts.get(id) else {
            continue;
        };
        for (radiant, face, printed) in [(false, &card.base, &def.base), (true, &card.radiant, &def.radiant)]
        {
            let flags = face.flags();
            // R10308000: the script flag is kept for games from before the keyword; no card of today sets it.
            assert_eq!(flags.stands_wide, None, "{id}: a wide card prints Wide");
            if printed.keywords.contains(&Keyword::Wide) {
                found.push(Wide { id: id.clone(), radiant, tribute: flags.tribute.unwrap_or(0) });
            }
        }
    }
    for id in KNOWN_WIDE {
        for radiant in [false, true] {
            assert!(
                found.iter().any(|wide| wide.id == id && wide.radiant == radiant),
                "{id} (radiant: {radiant}) is missing from the wide faces"
            );
        }
    }
    found
}

/// A board with `field` and `backrow` on p1's side; each seat's spare Spells keep R82 away.
fn board(field: Vec<Value>, backrow: Vec<Value>) -> Scenario {
    scenario(json!({
        "seed": "wide-fit",
        "p1": { "hand": [FILLER], "field": field, "backrow": backrow, "library": [FILLER, FILLER], "mana": 10 },
        "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
    }))
}

/// R5700060: every Unit and Field Spell p1 owns that enters from now on is GIGA.
fn hold_giga(s: &mut Scenario) {
    s.state_mut().players[P1].mods.push(PlayerModifier {
        id: "wide-fit-giga".to_string(),
        expiry: ModifierExpiry::Never,
        kind: ModifierKind::GigaUnitsAndFieldSpells,
    });
}

/// A fresh `def_id` in `player`'s hand, its `radiant` face.
fn held(s: &mut Scenario, def_id: &str, radiant: bool, player: PlayerId) -> CardInstance {
    let id = in_hand(s, def_id, player).id;
    s.state_mut().players[player]
        .hand
        .iter_mut()
        .filter(|card| card.id == id)
        .for_each(|card| card.radiant = radiant);
    s.card(id.as_str()).clone()
}

/// Takes `card` from p1's hand and sets it down at `slot`, no Tribute or mana paid.
fn put_down(s: &mut Scenario, mut card: CardInstance, slot: ZoneSlot, what: &str) -> CardInstance {
    s.state_mut().players[P1].hand.retain(|held| held.id != card.id);
    assert!(
        place_on_field(s.state_mut(), &mut card, slot, PlaceOnFieldOptions::default()),
        "{what}: it was not set down"
    );
    s.card(card.id.as_str()).clone()
}

/// p1's board with the face standing from unit lane `lane`, GIGA or not. The modifier is lifted once it is
/// down: its size was stamped as it entered, and a card played after it is its own size.
fn standing(wide: &Wide, giga: bool, lane: i32, field: Vec<Value>) -> (Scenario, CardInstance) {
    let mut s = board(field, vec![]);
    if giga {
        hold_giga(&mut s);
    }
    let card = held(&mut s, &wide.id, wide.radiant, P1);
    let slot = ZoneSlot { player: P1, row: Row::Units, lane };
    let card = put_down(&mut s, card, slot, &wide.what(giga));
    s.state_mut().players[P1].mods.clear();
    (s, card)
}

/// The lanes the face fills from `lane`: three, or its whole side once GIGA (R9762000).
fn span(giga: bool, lane: i32) -> Vec<i32> {
    if giga { (1..=row_size(Row::Units)).collect() } else { (lane..lane + 3).collect() }
}

/// The zones of `player`'s side the face fills from `lane`.
fn filled(giga: bool, lane: i32, player: PlayerId) -> Vec<ZoneSlot> {
    let rows: &[Row] = if giga { &[Row::Units, Row::Backrow] } else { &[Row::Units] };
    rows.iter()
        .flat_map(|&row| span(giga, lane).into_iter().map(move |lane| ZoneSlot { player, row, lane }))
        .collect()
}

/// GIGA or not, the blocker if there is one, and the lanes offered.
type Case = (bool, Option<(Row, i32)>, &'static [i32]);

#[test]
fn r9762000_r5865944_every_wide_card_is_refused_where_its_span_is_not_open() {
    for wide in wide_faces() {
        // The lanes of the Units its Tribute takes, clear of the blocker's.
        let paid = |lanes: [i32; 5]| -> Vec<Value> {
            lanes
                .into_iter()
                .take(wide.tribute as usize)
                .map(|lane| json!({ "def": VANILLA, "lane": lane }))
                .collect()
        };
        let offered = |s: &Scenario, card: &CardInstance, tributes: &[String]| -> Vec<i32> {
            legal_zones_for(s.state(), P1, card, tributes).into_iter().map(|zone| zone.lane).collect()
        };
        let cases: [Case; 5] = [
            (false, None, &[1, 2, 3]),
            (false, Some((Row::Units, 3)), &[]),
            (true, None, &[1]),
            (true, Some((Row::Units, 5)), &[]),
            (true, Some((Row::Backrow, 5)), &[]),
        ];
        for (giga, blocker, lanes) in cases {
            let what = format!("{}, blocker {blocker:?}", wide.what(giga));
            // A GIGA's Tribute comes from lanes 1 up, a narrower one's steps over lane 3.
            let tribute_lanes = if giga { [1, 2, 3, 4, 5] } else { [1, 2, 4, 5, 3] };
            let mut field = paid(tribute_lanes);
            let mut backrow = Vec::new();
            match blocker {
                Some((Row::Units, lane)) => field.push(json!({ "def": VANILLA, "lane": lane })),
                Some((Row::Backrow, lane)) => backrow.push(json!({ "def": TRAP, "lane": lane })),
                None => {}
            }
            let mut s = board(field, backrow);
            if giga {
                hold_giga(&mut s);
            }
            let card = held(&mut s, &wide.id, wide.radiant, P1);
            let tributes: Vec<String> = tribute_lanes
                .into_iter()
                .take(wide.tribute as usize)
                .map(|lane| s.unit_at(P1, lane).id)
                .collect();
            assert_eq!(offered(&s, &card, &tributes), lanes, "{what}");
            if blocker.is_none() {
                continue;
            }
            // The refusal is the zone's, not the Tribute's or the mana's.
            let refusal = if giga {
                "needs every zone on its side free"
            } else {
                "needs that lane and the next two open"
            };
            for lane in 1..=row_size(Row::Units) {
                let play = json!({ "zone": lane, "tributes": tributes });
                s.expect_refused_with(|s| s.play(card.id.as_str(), play), refusal);
            }
        }
    }
}

#[test]
fn r9699000_no_stack_card_is_listed_onto_any_wide_card() {
    let faces = wide_faces();
    let stack_cards: Vec<(&String, bool)> = jackioh_cards::CATALOG
        .iter()
        .flat_map(|(id, def)| {
            [(false, &def.base), (true, &def.radiant)]
                .into_iter()
                .filter(|(_, face)| face.keywords.iter().any(|k| k.kind() == KeywordKind::Stack))
                .map(move |(radiant, _)| (id, radiant))
        })
        .collect();
    assert!(!stack_cards.is_empty(), "no card with Stack was found");
    for wide in faces {
        for giga in [false, true] {
            let what = wide.what(giga);
            // Beside a wide card that leaves lanes, a plain Unit in lane 5 for a Stack Unit to top.
            let field = if giga { vec![] } else { vec![json!({ "def": VANILLA, "lane": 5 })] };
            let (mut s, card) = standing(&wide, giga, 1, field);
            assert_eq!(jackioh_engine::giga::lanes_of(&card), span(giga, 1), "{what}");
            let taken = filled(giga, 1, P1);
            for &(id, radiant) in &stack_cards {
                let mine = held(&mut s, id, radiant, P1);
                let listed: Vec<ZoneSlot> = legal_zones_for(s.state(), P1, &mine, &[])
                    .into_iter()
                    .map(|zone| ZoneSlot { player: P1, row: zone.row, lane: zone.lane })
                    .collect();
                let onto: Vec<&ZoneSlot> = listed.iter().filter(|zone| taken.contains(zone)).collect();
                assert!(onto.is_empty(), "{what}: {id} (radiant: {radiant}) is offered {onto:?}");
                if giga {
                    assert!(listed.is_empty(), "{what}: {id} (radiant: {radiant}): {listed:?}");
                } else if jackioh_cards::CATALOG[id.as_str()].type_ == CardType::Unit {
                    let plain = ZoneSlot { player: P1, row: Row::Units, lane: 5 };
                    assert!(listed.contains(&plain), "{id} stacks on a plain Unit: {listed:?}");
                }
                // R5238002: a card played on either side reads this one's zones from the other seat.
                let theirs = held(&mut s, id, radiant, P2);
                for zone in other_side_zones_for(s.state(), P2, &theirs) {
                    let slot = ZoneSlot { player: P1, row: zone.row, lane: zone.lane };
                    assert!(!taken.contains(&slot), "{what}: the other side's {id} is offered {slot:?}");
                }
            }
        }
    }
}

/// p1 swaps the boards (§6.3 Swap).
fn swap_boards(s: &mut Scenario) -> Vec<GameEvent> {
    let mut events: Vec<GameEvent> = Vec::new();
    let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
    {
        let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
        let mut ctx =
            make_context(&mut sink, None, HookOptions { controller: Some(P1), ..HookOptions::default() });
        let effect = swap(SwapArgs { what: Some(SwapWhat::Board) });
        (effect.apply)(&mut ctx);
    }
    s.state_mut().rng_cursor = rng.cursor();
    events
}

#[test]
fn r9699001_r9762001_a_board_swap_moves_every_wide_card_whole_or_bounces_it() {
    for wide in wide_faces() {
        for giga in [false, true] {
            let what = wide.what(giga);
            let lane = if giga { 1 } else { 2 };

            // Whole: the same lane on the other side, every zone of it.
            let (mut s, card) = standing(&wide, giga, lane, vec![]);
            assert_eq!(jackioh_engine::giga::lanes_of(&card), span(giga, lane), "{what}");
            swap_boards(&mut s);
            let landed = s.card(card.id.as_str()).clone();
            assert_eq!(landed.zone, Zone::Field { player: P2, row: Row::Units, lane }, "{what}");
            assert_eq!(jackioh_engine::giga::lanes_of(&landed), span(giga, lane), "{what}");
            for zone in filled(giga, lane, P2) {
                assert!(!is_empty(s.state(), zone), "{what}: {zone:?} is left open");
            }
            for zone in filled(giga, lane, P1) {
                assert!(is_empty(s.state(), zone), "{what}: {zone:?} is still filled");
            }

            // Bounced: the last zone of its span is held on the other side (R64).
            let (mut s, card) = standing(&wide, giga, lane, vec![]);
            let last = *filled(giga, lane, P2).last().expect("a zone");
            s.state_mut().reserved.push(ZoneRef { player: last.player, row: last.row, lane: last.lane });
            let events = swap_boards(&mut s);
            assert!(
                events.iter().any(
                    |event| matches!(event, GameEvent::Bounced { instance_id, .. } if *instance_id == card.id)
                ),
                "{what}: not bounced"
            );
            for player in [P1, P2] {
                for zone in filled(true, 1, player) {
                    let top = jackioh_engine::zones::card_at(s.state(), zone);
                    assert!(top.is_none_or(|top| top.id != card.id), "{what}: still at {zone:?}");
                }
            }
            // R11: a Unit token that leaves the field ceases to exist.
            let home = s.hand(P1).iter().any(|held| held.id == card.id);
            assert_eq!(home, !is_unit_token(s.state(), &card), "{what}: in its controller's hand");
        }
    }
}

/// R5865855: not GIGA, which fills its side from the backrow too (R9762000).
#[test]
fn r5865855_every_wide_card_set_face_down_takes_one_zone() {
    for wide in wide_faces() {
        let what = wide.what(false);
        let mut s = board(vec![], vec![]);
        let mut card = held(&mut s, &wide.id, wide.radiant, P1);
        card.set_as = Some(SetAs {
            reveal: RevealAt::Cloaked,
            set_turn: s.state().turn - 1,
            echo: None,
            revealing: None,
        });
        let slot = ZoneSlot { player: P1, row: Row::Backrow, lane: 1 };
        let card = put_down(&mut s, card, slot, &what);
        assert_eq!(card.wide, None, "{what}");
        assert_eq!(jackioh_engine::giga::lanes_of(&card), vec![1], "{what}");
        for zone in filled(true, 1, P1) {
            assert_eq!(is_empty(s.state(), zone), zone != slot, "{what}: {zone:?}");
        }
    }
}
