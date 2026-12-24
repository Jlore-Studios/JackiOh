//! R8972000: an aura whose text names "your Units" reaches its controller's Units, in either row, and none of
//! their other cards. Each such face in the catalog is read acting, then Vanilla'd, which turns its aura off.

use jackioh_cards::{CATALOG, scripts_of};
use jackioh_engine::subsystems::QUEST_MEMORY_KEY;
use jackioh_engine::testkit::PlayerId::P1;
use jackioh_engine::testkit::*;

use super::scenario;

const PHRASES: [&str; 4] =
    ["Your Units have", "your Units have", "Your hero and Units have", "Your Units and hero are"];
/// C #90 In Too Deep: reward M's "Aura: your Units have Indestructible" is in its quest line, not on its face.
const IN_TOO_DEEP: &str = "classic-090";
/// VG #19 Minion's Foot, "Your cards have Crit +5": the control, which reaches every card read here.
const MINIONS_FOOT: &str = "vainglorious-019";
/// The cards issue #8972 found reaching every card of their controller.
const FIXED: [&str; 11] = [
    IN_TOO_DEEP,
    "vainglorious-007",
    "vainglorious-008",
    "vainglorious-020",
    "vainglorious-024",
    "vainglorious-025",
    "vainglorious-026",
    "vainglorious-027",
    "vainglorious-029",
    "vainglorious-092",
    "vainglorious-131",
];
const BODY: &str = "stand-in (0) 2/9";
const TRAP: &str = "core-018";
const FIELD_SPELL: &str = "stand-in (0) Field Spell";
const SPELL: &str = "stand-in (0) Spell";
const SOURCE_LANE: i32 = 3;
const STANDING_LANE: i32 = 4;

/// Which of P1's cards the aura of `id` changes: its Units (unit zone, backrow), then its other cards.
fn reached(id: &str, radiant: bool) -> (Vec<&'static str>, Vec<&'static str>) {
    let source = json!({ "def": id, "radiant": radiant, "faceUp": true, "lane": SOURCE_LANE });
    let mut field = vec![json!({ "def": BODY, "lane": 1 }), json!({ "def": BODY, "lane": 2 })];
    let mut backrow =
        vec![json!({ "def": TRAP, "lane": 1 }), json!({ "def": FIELD_SPELL, "faceUp": true, "lane": 2 })];
    if CATALOG[id].type_ == CardType::Unit {
        field.push(source);
    } else {
        backrow.push(source);
    }
    let mut s = scenario(json!({ "p1": { "field": field, "backrow": backrow } }));
    if id == IN_TOO_DEEP {
        let line = json!({ "active": [], "progress": {}, "done": ["10"], "auras": ["M"], "waiting": [] });
        s.card_mut(id).memory.insert(QUEST_MEMORY_KEY.to_string(), line);
    }
    let source = s.card(id).id.clone();
    let mut standing = s.unit_at(P1, 2);
    let state = s.state_mut();
    assert!(remove_from_field(state, &standing, RemoveFromFieldOptions::default()));
    let slot = ZoneSlot { player: P1, row: Row::Backrow, lane: STANDING_LANE };
    assert!(place_standing_on_field(state, &mut standing, slot, PlaceOnFieldOptions::default()));
    let spell = new_instance(state, SPELL, P1, Zone::Resolving { player: P1 });
    let backrow_card = |lane| s.backrow(P1, lane).expect("a backrow card");
    let units = [("Unit", s.unit_at(P1, 1)), ("standing Unit", backrow_card(STANDING_LANE))];
    let others =
        [("set Trap", backrow_card(1)), ("Field Spell", backrow_card(2)), ("resolving Spell", spell)];
    let acting = s.state().clone();
    s.card_mut(&source).vanilla = true;
    let silent = s.state();
    let changed = |cards: &[(&'static str, CardInstance)]| {
        cards
            .iter()
            .filter(|(_, card)| layers::unit_view(&acting, card) != layers::unit_view(silent, card))
            .map(|(name, _)| *name)
            .collect::<Vec<_>>()
    };
    (changed(&units), changed(&others))
}

#[test]
fn r8972000_an_aura_naming_your_units_reaches_no_other_card() {
    jackioh_cards::register_all();
    let all_scripts = scripts_of();
    let mut read = Vec::new();
    let mut wrong = Vec::new();
    for (id, def) in CATALOG.iter() {
        let Some(scripts) = all_scripts.get(id) else { continue };
        for (radiant, face, script) in
            [(false, &def.base, &scripts.base), (true, &def.radiant, &scripts.radiant)]
        {
            let named = PHRASES.iter().any(|phrase| face.text.contains(phrase)) || id == IN_TOO_DEEP;
            if script.aura.is_none() || !named {
                continue;
            }
            read.push(id.as_str());
            let (units, others) = reached(id, radiant);
            if !others.is_empty() {
                wrong.push(format!("{id} {} (radiant {radiant}) reaches {others:?}", def.name));
            }
            if FIXED.contains(&id.as_str()) {
                assert_eq!(units, ["Unit", "standing Unit"], "{id} (radiant {radiant})");
            }
        }
    }
    for id in FIXED {
        assert_eq!(read.iter().filter(|read| **read == id).count(), 2, "{id}: both faces read");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn r5237008_an_aura_naming_your_cards_reaches_every_one_of_them() {
    for radiant in [false, true] {
        let (units, others) = reached(MINIONS_FOOT, radiant);
        assert_eq!(units, ["Unit", "standing Unit"]);
        assert_eq!(others, ["set Trap", "Field Spell", "resolving Spell"]);
    }
}
