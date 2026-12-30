//! SPEC §8.18 BG #31 Starfleet Commander (R9249052, R9249053, R9253000, R9964002).
//! The skirmish reads the flag at each step, so one that arrives late launches a Starship already due.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-031";

fn commander(pieces: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            launches_starship_at: Some(pieces),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: commander(3),
        radiant: commander(2),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::skirmish::{Skirmish, launch_waiting};
    use jackioh_engine::state::StarshipPieceRecord;

    /// Whether its side's Starship of `pieces` launches with it still standing.
    fn launches(radiant: bool, pieces: usize) -> bool {
        let s = scenario(json!({ "p1": { "field": [card_spec(ID, radiant)] } }));
        let mut state = s.state().clone();
        let mut skirmish = Skirmish::default();
        let padding = StarshipPieceRecord {
            def_id: "stinkyscapeplusplus-028".into(),
            ..StarshipPieceRecord::default()
        };
        skirmish.starships.p1.pieces = vec![padding; pieces];
        state.skirmish = Some(skirmish);
        launch_waiting(&mut state, P1) && launched_starship_of(&state, P1).is_some()
    }

    #[test]
    fn r9964002_it_has_no_keyword_on_either_face() {
        let card = crate::card_def(ID);
        assert!(card.base.keywords.is_empty() && card.radiant.keywords.is_empty());
    }

    #[test]
    fn base_launches_at_3_pieces() {
        assert_eq!([2, 3, 4].map(|pieces| launches(false, pieces)), [false, true, true]);
    }

    #[test]
    fn radiant_launches_at_2() {
        assert_eq!([1, 2, 3].map(|pieces| launches(true, pieces)), [false, true, true]);
    }
}
