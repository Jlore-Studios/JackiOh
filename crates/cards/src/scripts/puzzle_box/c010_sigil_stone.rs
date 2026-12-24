//! SPEC §8.17 PB #10 Sigil Stone (R8363000, R8364001).
//! Declared zone picks (R81) on either side and in either row, a held zone among them; one Locked already is
//! never offered.

use jackioh_engine::effects::{LockArgs, ZoneSpec, lock};
use jackioh_engine::prelude::*;
use jackioh_engine::zones::{ZoneSlot, is_locked};

pub const ID: &str = "puzzlebox-010";

/// The picks' check: a zone not Locked yet.
const OPEN_ZONE: &str = "unlockedZone";
const BASE_ZONES: i32 = 1;
const RADIANT_ZONES: i32 = 2;

fn sigil(zones: i32) -> Script {
    Script {
        targets: vec![TargetDecl::zone(
            zones,
            zones,
            json!({ "side": "any", "of": ["zone"], "anyZone": true, "check": OPEN_ZONE }),
        )],
        target_checks: IndexMap::from([(
            OPEN_ZONE,
            target_check(|args| match args.selection {
                Selection::Zone { player, row, lane } => {
                    !is_locked(args.state, ZoneSlot { player: *player, row: *row, lane: *lane })
                }
                _ => false,
            }),
        )]),
        cry: Some(hook(|ctx| {
            ctx.targets
                .iter()
                .filter_map(|selection| match selection {
                    Selection::Zone { player, row, lane } => {
                        let side = if *player == ctx.controller { PlayerSpec::SelfSide } else { PlayerSpec::Enemy };
                        Some(lock(LockArgs {
                            zone: ZoneSpec::Lane { row: *row, lane: *lane, player: Some(side) },
                        }))
                    }
                    _ => None,
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: sigil(BASE_ZONES), radiant: sigil(RADIANT_ZONES) }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": crate::filler(2) },
            "p2": { "field": [VANILLA], "library": crate::filler(2) },
        }))
    }

    fn zone(player: &str, row: &str, lane: i32) -> Value {
        json!({ "pick": "zone", "player": player, "row": row, "lane": lane })
    }

    fn locked(s: &Scenario, player: PlayerId, row: Row, lane: i32) -> bool {
        jackioh_engine::zones::is_locked(s.state(), ZoneSlot { player, row, lane })
    }

    #[test]
    fn r8364001_base_locks_one_zone_held_or_open() {
        let mut s = board(false);
        assert_eq!(s.play_targets(ID).len(), 20, "both rows of both sides");
        s.play(ID, json!({ "targets": [zone("p2", "units", 1)] }));
        assert!(locked(&s, P2, Row::Units, 1));
        assert!(s.unit(P2, 1).is_some(), "the Unit there stands");
        assert!(!locked(&s, P2, Row::Units, 2));
    }

    #[test]
    fn r8364001_radiant_locks_two_zones_on_any_side() {
        let mut s = board(true);
        s.play(ID, json!({ "targets": [zone("p1", "units", 3), zone("p2", "backrow", 2)] }));
        assert!(locked(&s, P1, Row::Units, 3));
        assert!(locked(&s, P2, Row::Backrow, 2));
    }
}
