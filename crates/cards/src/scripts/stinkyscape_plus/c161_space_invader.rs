//! SPEC §8.12 S+ #161 Space Invader (R1420, R3535000, R7619000).
//! "The first time your turn starts": its Start of turn (R62) behind the first-time mark (`first_time`,
//! R7619000), so a copy answers at its own next one. The text is `summon_copy` (R57): a new instance, its
//! first time unspent, in the leftmost open unit zone (R64, no Cry, R1), Radiant if this is; a full unit row
//! summons none and spends the first time all the same. Starship Piece is catalog data (R1852000).
//! Row: R767000, R3536000.

use jackioh_engine::prelude::*;

use crate::first_time::{first_time, first_time_preview};

pub const ID: &str = "stinkyscapeplus-161";

pub fn script() -> CardScripts {
    let base = Script {
        start_of_turn: Some(hook(|ctx| {
            first_time(
                ctx,
                vec![summon_copy(json_as(json!({ "of": { "of": "self" } })))],
            )
        })),
        preview: Some(first_time_preview("The first time your turn starts")),
        ..Script::default()
    };
    // Same script: Starship Piece on the Radiant face is catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use jackioh_engine::prelude::*;

    pub fn script() -> CardScripts {
        let base = Script {
            start_of_turn: Some(hook(|_ctx| {
                vec![evolve(json_as(json!({ "target": { "of": "self" } })))]
            })),
            evolve: Some(hook(|_ctx| {
                vec![summon_copy(json_as(json!({ "of": { "of": "self" } })))]
            })),
            ..Script::default()
        };
        let radiant = base.clone();
        CardScripts { base, radiant }
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn board(radiant: bool, others: usize) -> Scenario {
        let mut field = vec![json!(card_spec(ID, radiant))];
        field.extend((0..others).map(|_| json!(VANILLA)));
        scenario(json!({
            "p1": { "hand": [VANILLA], "field": field, "library": crate::filler(8) },
            "p2": { "hand": [VANILLA], "library": crate::filler(8) },
        }))
    }

    fn invaders(s: &Scenario) -> Vec<CardInstance> {
        (1..=5)
            .filter_map(|lane| s.unit(P1, lane))
            .filter(|card| card.def_id == ID)
            .collect()
    }

    fn copies(s: &Scenario) -> usize {
        s.events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Summoned { def_id, .. } if def_id == ID))
            .count()
    }

    fn own_turn(s: &mut Scenario) {
        s.end_turn();
        s.end_turn();
    }

    mod base {
        use super::*;

        #[test]
        fn its_first_start_of_turn_summons_one_copy() {
            let mut s = board(false, 0);
            let first = s.unit_at(P1, 1);
            s.end_turn();
            assert_eq!(invaders(&s).len(), 1, "the other seat's turn holds nothing");
            assert!(!first_time_spent(&s, &first));
            s.end_turn();
            let all = invaders(&s);
            assert_eq!(all.len(), 2);
            assert_eq!(s.unit_at(P1, 2).def_id, ID, "R64: the leftmost open zone");
            let copy = s.unit_at(P1, 2);
            assert!(!copy.radiant);
            s.expect_stats(&copy, json!({ "attack": 2, "health": 2 }));
            assert_eq!(copies(&s), 1);
            assert!(s.state().pending.is_none(), "it opens no prompt");
        }

        #[test]
        fn each_copy_copies_at_its_own_next_start_of_turn() {
            let mut s = board(false, 0);
            own_turn(&mut s);
            assert_eq!((invaders(&s).len(), copies(&s)), (2, 1));
            own_turn(&mut s);
            assert_eq!(
                (invaders(&s).len(), copies(&s)),
                (3, 2),
                "the first copy copied"
            );
            own_turn(&mut s);
            assert_eq!(
                (invaders(&s).len(), copies(&s)),
                (4, 3),
                "one new copy a turn"
            );
        }

        #[test]
        fn a_full_unit_row_summons_no_copy() {
            let mut s = board(false, 4);
            let invader = s.unit_at(P1, 1);
            own_turn(&mut s);
            assert!(first_time_spent(&s, &invader), "the first time is spent though no copy fits");
            assert_eq!(invaders(&s).len(), 1);
            assert_eq!(copies(&s), 0);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_copy_is_a_radiant_space_invader_with_starship_piece() {
            let mut s = board(true, 0);
            let first = s.unit_at(P1, 1);
            s.expect_stats(&first, json!({ "attack": 4, "health": 4 }));
            assert!(has_keyword(&s.stats(&first).keywords, KeywordKind::StarshipPiece));
            own_turn(&mut s);
            let copy = s.unit_at(P1, 2);
            assert_eq!(copy.def_id, ID);
            assert!(copy.radiant);
            s.expect_stats(&copy, json!({ "attack": 4, "health": 4 }));
            own_turn(&mut s);
            assert_eq!((invaders(&s).len(), copies(&s)), (3, 2));
        }
    }
}
