//! SPEC §8.16 VG #216 Superscout 2000 (R5865100, R81, R384, R5236000, R5236002, R8688001, R767000).
//! Activate twice a turn (R384), spending a Durability (R5236000), spent out to the graveyard (R5236002): its
//! mode (R81) picks VG #115 Scout Mine or VG #114 Scout Trap, which has Stack and Two-Man-R, and a prompt the
//! zone of its controller's side it is summoned into face-down (R10742013), then how it enters a Unit's
//! (R10742011); the Radiant face's is Radiant. `script_before_10742` takes the leftmost open backrow zone.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-216";

const SCOUT_TRAP: &str = "vainglorious-114";
const SCOUT_MINE: &str = "vainglorious-115";
const USES: i32 = 2;
/// R767000: before #10343.
const EARLIER_USES: i32 = 1;
const MINE: &str = "mine";
const TRAP: &str = "trap";

const MINE_STEP: &str = "scoutMineZone";
const TRAP_STEP: &str = "scoutTrapZone";
const PLACE_PROMPT: &str = "Choose a zone for the Scout";

/// R10742013: what each Scout is given.
fn scout_args(def_id: &str, radiant: bool) -> PlaceOnChosenZoneArgs {
    PlaceOnChosenZoneArgs {
        def_id: def_id.to_string(),
        radiant,
        keywords: vec![Keyword::Stack, Keyword::TwoManR],
        own_side: true,
    }
}

fn scout_step(def_id: &str) -> &'static str {
    if identity_of(def_id) == SCOUT_MINE { MINE_STEP } else { TRAP_STEP }
}

fn ask_scout_zone(def_id: &str) -> Effect {
    ask_stack_zone(AskStackZoneArgs {
        step: scout_step(def_id).to_string(),
        def_id: def_id.to_string(),
        prompt: PLACE_PROMPT.to_string(),
        left: 1,
        keywords: vec![Keyword::Stack, Keyword::TwoManR],
        own_side: true,
    })
}

fn place_scout(def_id: &'static str, radiant: bool) -> Hook {
    hook(move |ctx| {
        let scout = scout_args(def_id, radiant);
        vec![if way_in_unasked(ctx, &scout) {
            ask_way_in(scout_step(def_id), scout)
        } else {
            place_on_chosen_zone(scout)
        }]
    })
}

fn face(radiant: bool, uses: i32, picks_zone: bool) -> Script {
    let scout = ActivationDecl {
        id: "scout".to_string(),
        label: if radiant {
            "Summon a Radiant Scout Mine or a Radiant Scout Trap".to_string()
        } else {
            "Summon a Scout Mine or a Scout Trap".to_string()
        },
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: Vec::new(),
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: vec![MINE.to_string(), TRAP.to_string()],
        }],
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let def_id = match ctx.modes.first().map(String::as_str) {
                Some(MINE) => SCOUT_MINE,
                Some(TRAP) => SCOUT_TRAP,
                _ => return Vec::new(),
            };
            if picks_zone {
                return vec![ask_scout_zone(def_id)];
            }
            vec![summon(json_as(json!({ "defId": def_id, "radiant": radiant })))]
        }),
    };
    Script {
        activations: vec![scout],
        resume: if picks_zone {
            [SCOUT_MINE, SCOUT_TRAP]
                .into_iter()
                .map(|def_id| (scout_step(def_id), place_scout(def_id, radiant)))
                .collect()
        } else {
            IndexMap::new()
        },
        // R8688001: the Activate's mode picker draws Scout Mine and Scout Trap as cards.
        mode_cards: vec![ModeCard::new(MINE, SCOUT_MINE), ModeCard::new(TRAP, SCOUT_TRAP)],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, USES, true),
        radiant: face(true, USES, true),
    }
}

/// R767000: before #10742, into the leftmost open backrow zone.
pub fn script_before_10742() -> CardScripts {
    CardScripts {
        base: face(false, USES, false),
        radiant: face(true, USES, false),
    }
}

/// R767000: before #10343, one Activate a turn.
pub fn script_before_10343() -> CardScripts {
    CardScripts {
        base: face(false, EARLIER_USES, false),
        radiant: face(true, EARLIER_USES, false),
    }
}

#[cfg(test)]
mod tests {
    use super::script_before_10742;
    use crate::testing::*;
    use jackioh_engine::zones::{lies_on_unit_zone, rears_at};

    fn superscout(radiant: bool) -> Scenario {
        superscout_beside(radiant, json!([]))
    }

    fn superscout_beside(radiant: bool, field: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "field": field,
                "hand": [FILLER],
                "backrow": [{ "def": super::ID, "radiant": radiant, "faceUp": true }],
                "library": filler(8),
            },
            "p2": { "hand": [FILLER], "library": filler(8) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s
    }

    /// R8688001: its controller's view of it maps each mode to the card it summons; the other seat's none.
    fn mode_cards_of(s: &Scenario, seat: PlayerId) -> Option<Value> {
        let id = s.backrow(P1, 1).map(|card| card.id).expect("Superscout in lane 1");
        fn find(value: &Value, id: &str) -> Option<Value> {
            match value {
                Value::Object(fields) if fields.get("instanceId").and_then(Value::as_str) == Some(id) => {
                    Some(fields.get("modeCards").cloned().unwrap_or(Value::Null))
                }
                Value::Object(fields) => fields.values().find_map(|field| find(field, id)),
                Value::Array(items) => items.iter().find_map(|item| find(item, id)),
                _ => None,
            }
        }
        find(&js(&s.view(seat)), &id).filter(|cards| !cards.is_null())
    }

    /// The Activate, its Scout put in the leftmost open backrow zone.
    fn scout(s: &mut Scenario, mode: &str) {
        ask(s, mode);
        let lane = (1..=row_size(Row::Backrow)).find(|lane| s.backrow(P1, *lane).is_none()).expect("an open zone");
        s.answer(zone("backrow", lane));
    }

    fn ask(s: &mut Scenario, mode: &str) {
        s.activate(super::ID, json!({ "ability": "scout", "modes": [mode] }));
    }

    fn zone(row: &str, lane: i32) -> Value {
        json!([{ "pick": "zone", "player": "p1", "row": row, "lane": lane }])
    }

    #[test]
    fn r10742013_its_player_picks_any_zone_of_their_side_a_scout_can_enter() {
        let mut s = superscout_beside(false, json!([{ "def": "stand-in (1) 2/2", "lane": 2 }]));
        ask(&mut s, super::MINE);
        let offered = s.state().pending.as_ref().map_or(0, |pending| pending.options.len());
        // Every backrow zone, its own among them by Stack, and the Unit's.
        assert_eq!(offered, row_size(Row::Backrow) as usize + 1);
        let empty = json_as::<Selection>(zone("units", 1)[0].clone());
        let options = &s.state().pending.as_ref().expect("a zone prompt").options;
        assert!(options.iter().all(|option| option.selection != empty), "no Unit acts in lane 1");
        s.answer(zone("units", 2));
        // §6.2: no Scout is Flexible, so Stack takes it atop no Unit, and the right is its one way in.
        assert!(s.state().pending.is_none());
        let slot = ZoneSlot { player: P1, row: Row::Units, lane: 2 };
        let rears = rears_at(s.state(), slot);
        assert_eq!(rears.len(), 1);
        assert_eq!(rears[0].def_id, super::SCOUT_MINE);
        assert!(lies_on_unit_zone(s.state(), &rears[0]) && rears[0].face_up != Some(true));
    }

    #[test]
    fn r767000_before_10742_a_scout_took_the_leftmost_open_backrow_zone() {
        crate::register_all();
        crate::under_kept(super::ID, script_before_10742(), || {
            let mut s = superscout(false);
            ask(&mut s, super::MINE);
            assert!(s.state().pending.is_none());
            assert_eq!(s.backrow(P1, 2).map(|card| card.def_id), Some(super::SCOUT_MINE.to_string()));
        });
    }

    fn set_scouts(s: &Scenario) -> Vec<CardInstance> {
        (1..=row_size(Row::Backrow))
            .filter_map(|lane| s.backrow(P1, lane))
            .filter(|card| card.def_id != super::ID)
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r8688001_its_controller_sees_which_card_each_mode_summons() {
            let s = superscout(false);
            let expected = json!({
                super::super::MINE: { "defId": super::super::SCOUT_MINE },
                super::super::TRAP: { "defId": super::super::SCOUT_TRAP },
            });
            assert_eq!(mode_cards_of(&s, P1), Some(expected));
            assert_eq!(mode_cards_of(&s, P2), None);
        }

        #[test]
        fn r81_its_mode_summons_a_scout_mine_face_down() {
            let mut s = superscout(false);
            scout(&mut s, super::super::MINE);
            let set = set_scouts(&s);
            assert_eq!(def_ids(&set), vec![super::super::SCOUT_MINE.to_string()]);
            assert!(set[0].face_up != Some(true) && !set[0].radiant);
        }

        #[test]
        fn r384_r5236002_a_scout_trap_a_turn_until_its_durability_is_spent() {
            let mut s = superscout(false);
            for _ in 0..4 {
                scout(&mut s, super::super::TRAP);
                s.end_turn();
                s.end_turn();
            }
            let set = set_scouts(&s);
            assert_eq!(set.len(), 4);
            assert!(set.iter().all(|card| card.def_id == super::super::SCOUT_TRAP));
            s.expect_in_zone(super::super::ID, "graveyard");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r81_summons_a_radiant_scout() {
            let mut s = superscout(true);
            scout(&mut s, super::super::TRAP);
            let set = set_scouts(&s);
            assert_eq!(def_ids(&set), vec![super::super::SCOUT_TRAP.to_string()]);
            assert!(set[0].radiant && set[0].face_up != Some(true));
        }
    }
}
