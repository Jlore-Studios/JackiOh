//! SPEC §8.16 VG #216 Superscout 2000 (R5865100, R81, R384, R5236000, R5236002, R8688001, R767000).
//! Activate twice a turn (R384), spending a Durability (R5236000), spent out to the graveyard (R5236002): its
//! mode (R81) picks VG #115 Scout Mine or VG #114 Scout Trap, summoned into its controller's leftmost open
//! backrow zone face-down, as a Trap lands; the Radiant face's is Radiant. With none open it fizzles.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-216";

const SCOUT_TRAP: &str = "vainglorious-114";
const SCOUT_MINE: &str = "vainglorious-115";
const USES: i32 = 2;
/// R767000: before #10343.
const EARLIER_USES: i32 = 1;
const MINE: &str = "mine";
const TRAP: &str = "trap";

fn face(radiant: bool, uses: i32) -> Script {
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
            vec![summon(json_as(json!({ "defId": def_id, "radiant": radiant })))]
        }),
    };
    Script {
        activations: vec![scout],
        // R8688001: the Activate's mode picker draws Scout Mine and Scout Trap as cards.
        mode_cards: vec![ModeCard::new(MINE, SCOUT_MINE), ModeCard::new(TRAP, SCOUT_TRAP)],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, USES),
        radiant: face(true, USES),
    }
}

/// R767000: before #10343, one Activate a turn.
pub fn script_before_10343() -> CardScripts {
    CardScripts {
        base: face(false, EARLIER_USES),
        radiant: face(true, EARLIER_USES),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    fn superscout(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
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

    fn scout(s: &mut Scenario, mode: &str) {
        s.activate(super::ID, json!({ "ability": "scout", "modes": [mode] }));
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
