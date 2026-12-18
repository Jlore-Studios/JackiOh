//! SPEC §8.16 VG #127 Silvernail (R5865100, R7770008).
//! Ranged is catalog data. Cry: a tripwire (engine F's `stretch_tripwire`, E26) across the enemy unit row or
//! backrow, the one its controller chose as it was played (a Choose one); the Radiant face stretches both. A
//! card the opponent then plays into a zone of a wired row Locks that zone (R7770008), for the rest of the game.

use jackioh_engine::effects::{StretchTripwireArgs, stretch_tripwire};
use jackioh_engine::prelude::*;
use jackioh_engine::zones::BOTH_ROWS;

pub const ID: &str = "vainglorious-127";

pub const UNIT_ZONES_MODE: &str = "unit zones";
pub const BACKROW_ZONES_MODE: &str = "backrow zones";
const MODES: [&str; 2] = [UNIT_ZONES_MODE, BACKROW_ZONES_MODE];

fn wire(rows: Vec<Row>) -> Effect {
    stretch_tripwire(StretchTripwireArgs { rows, player: None })
}

fn base() -> Script {
    Script {
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: MODES.iter().map(|mode| (*mode).to_string()).collect(),
        }],
        cry: Some(hook(|ctx| {
            let row = match ctx.modes.first().map(String::as_str) {
                Some(UNIT_ZONES_MODE) => Row::Units,
                Some(BACKROW_ZONES_MODE) => Row::Backrow,
                _ => return vec![],
            };
            vec![wire(vec![row])]
        })),
        ..Script::default()
    }
}

fn radiant() -> Script {
    Script {
        cry: Some(hook(|_ctx| vec![wire(BOTH_ROWS.to_vec())])),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: base(),
        radiant: radiant(),
    }
}

#[cfg(test)]
mod tests {
    use super::{BACKROW_ZONES_MODE, ID, UNIT_ZONES_MODE};
    use crate::testing::*;
    use jackioh_engine::effects::tripwired;
    use jackioh_engine::zones::is_locked;

    const UNIT: &str = "stand-in (1) 2/2";
    const TRAP: &str = "stand-in (1) Trap";

    fn board(radiant: bool) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "silvernail",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": crate::filler(4), "mana": 10 },
            "p2": { "hand": [UNIT, TRAP, FILLER], "library": crate::filler(4), "mana": 10 },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn locked(s: &Scenario, row: Row, lane: i32) -> bool {
        is_locked(
            s.state(),
            ZoneSlot {
                player: P2,
                row,
                lane,
            },
        )
    }

    #[test]
    fn base_wires_the_chosen_unit_row_and_a_unit_played_there_locks_its_zone() {
        let mut s = board(false);
        s.play(ID, json!({ "zone": 1, "modes": [UNIT_ZONES_MODE] }));
        assert!(tripwired(s.state(), P2, Row::Units));
        assert!(!tripwired(s.state(), P2, Row::Backrow));
        s.end_turn();
        s.play(UNIT, json!({ "zone": 3 }));
        assert!(locked(&s, Row::Units, 3));
        s.play(TRAP, json!({ "zone": 2 }));
        assert!(!locked(&s, Row::Backrow, 2));
    }

    #[test]
    fn base_wires_the_chosen_backrow_instead() {
        let mut s = board(false);
        s.play(ID, json!({ "zone": 1, "modes": [BACKROW_ZONES_MODE] }));
        assert!(tripwired(s.state(), P2, Row::Backrow));
        assert!(!tripwired(s.state(), P2, Row::Units));
        s.end_turn();
        s.play(TRAP, json!({ "zone": 4 }));
        assert!(locked(&s, Row::Backrow, 4));
    }

    #[test]
    fn radiant_wires_both_rows() {
        let mut s = board(true);
        s.play(ID, json!({ "zone": 1 }));
        assert!(tripwired(s.state(), P2, Row::Units) && tripwired(s.state(), P2, Row::Backrow));
        assert!(!tripwired(s.state(), P1, Row::Units));
        s.end_turn();
        s.play(UNIT, json!({ "zone": 5 }));
        s.play(TRAP, json!({ "zone": 1 }));
        assert!(locked(&s, Row::Units, 5) && locked(&s, Row::Backrow, 1));
    }
}
