//! SPEC §8.16 VS #A12.2 Masked, an Artifact (R6063407, R6063204, R64, R129, §3.2).
//! Start of game (R6063204): `masks` (2) Masochism Masks (Core #65) summoned onto its seat's side, Radiant on the
//! Radiant face (R6063407): a summoned Field Spell lands face-up in the backrow's leftmost open zone (§3.2, R64),
//! none where none is open (R129). Each is then the plain Field Spell, its start-of-turn choice its controller's.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-a12-2";

/// Masochism Mask, Core #65.
const MASK: &str = "core-065";

fn masked(radiant: bool) -> Script {
    Script {
        start_of_game: Some(hook(move |ctx| {
            (0..param(&*ctx, "masks"))
                .map(|_| summon(json_as(json!({ "defId": MASK, "radiant": radiant }))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: masked(false),
        radiant: masked(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::{ID, MASK};

    /// The Masochism Masks in `player`'s backrow, lane by lane: (lane, Radiant, face-up).
    fn masks(s: &Scenario, player: PlayerId) -> Vec<(i32, bool, bool)> {
        (1..=5)
            .filter_map(|lane| s.backrow(player, lane).map(|card| (lane, card)))
            .filter(|(_, card)| card.def_id == MASK)
            .map(|(lane, card)| (lane, card.radiant, card.face_up == Some(true)))
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r6063407_its_seat_starts_with_two_masochism_masks() {
            let s = crate::begun_with_artifacts("masked", &[(ID, false)], &[]);
            assert_eq!(masks(&s, P1), vec![(1, false, true), (2, false, true)]);
            assert!(masks(&s, P2).is_empty());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063407_its_seat_starts_with_two_radiant_masochism_masks() {
            let s = crate::begun_with_artifacts("masked-radiant", &[(ID, true)], &[]);
            assert_eq!(masks(&s, P1), vec![(1, true, true), (2, true, true)]);
        }
    }
}
