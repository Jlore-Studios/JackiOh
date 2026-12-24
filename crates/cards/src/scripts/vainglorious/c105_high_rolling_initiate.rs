//! SPEC §8.16 VG #105 High Rolling Initiate (R5865100, R7758000, R7783000, R7768001, R380, R74).
//! Cry: a `PlayerLucky` modifier of `LUCKY` (Radiant `RADIANT_LUCKY`, the list's "spell damage +3" read as
//! Lucky +3, VG4) that never expires: every card its controller controls rolls with that much more luck
//! (R7783000). Death: `add_random_from_catalog` of `CARDS` cards from E19's luck-based pool (R7768001), each
//! its own draw from the pool's sets (R380); Radiant: each made Radiant (R74).

use jackioh_engine::effects::{AddRandomFromCatalogArgs, add_random_from_catalog};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-105";

/// "Gain Lucky +2" for the rest of the game.
const LUCKY: i32 = 2;
/// The Radiant face's "+3" (VG4).
const RADIANT_LUCKY: i32 = 3;
/// "Add two cards".
const CARDS: i32 = 2;

pub(crate) fn face(radiant: bool, pool: fn() -> CatalogQueryArgs) -> Script {
    let amount = if radiant { RADIANT_LUCKY } else { LUCKY };
    Script {
        cry: Some(hook(move |ctx| {
            let amount = param_or(&*ctx, "lucky", amount);
            vec![add_player_modifier(json_as(json!({
                "mod": { "expiry": { "until": "never" }, "kind": "playerLucky", "amount": amount },
            })))]
        })),
        death: Some(hook(move |ctx| {
            vec![add_random_from_catalog(AddRandomFromCatalogArgs {
                query: Some(pool()),
                count: Some(param_or(&*ctx, "cards", CARDS)),
                radiant: radiant.then_some(true),
                ..AddRandomFromCatalogArgs::default()
            })]
        })),
        ..Script::default()
    }
}

/// R7768001: a call, not a bare function path: `spec index` lists a pool's drawers by their calls.
fn luck_pool() -> CatalogQueryArgs {
    crate::query::benefit_from_luck()
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, luck_pool),
        radiant: face(true, luck_pool),
    }
}

#[cfg(test)]
mod tests {
    use super::{CARDS, ID, LUCKY, RADIANT_LUCKY};
    use crate::testing::*;

    /// Kills a 4/4 Initiate (8/8 Radiant) as it attacks.
    const WALL: &str = "stand-in (1) 9/40";

    fn cast(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "vg-105-cry",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4), "mana": 3 },
            "p2": idle(),
        }));
        s.play(ID, json!({}));
        s
    }

    fn dies(seed: &str, radiant: bool) -> Vec<CardInstance> {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "field": [card_spec(ID, radiant)], "hand": [FILLER], "library": filler(4) },
            "p2": { "field": [WALL], "hand": [FILLER], "library": filler(4) },
        }));
        let initiate = s.unit_at(P1, 1);
        let wall = s.unit_at(P2, 1);
        s.attack(&initiate, &wall);
        s.expect_in_zone(&initiate, "graveyard");
        s.hand(P1).into_iter().skip(1).collect()
    }

    fn assert_luck_based(added: &[CardInstance], radiant: bool) {
        assert_eq!(added.len(), CARDS as usize);
        for card in added {
            let def = card_def(&card.def_id);
            assert!(crate::query::benefits_from_luck(&def), "{}", def.id);
            assert!(!def.token, "{}", def.id);
            assert_eq!(card.radiant, radiant, "{}", def.id);
        }
    }

    /// The net luck a hand card of `player` rolls with.
    fn hand_luck(s: &Scenario, player: PlayerId) -> i32 {
        let card = s.hand(player).into_iter().next().expect("a hand card");
        lucky_on(s.state(), &card)
    }

    mod base {
        use super::*;

        #[test]
        fn r7783000_its_cry_gives_its_controllers_cards_lucky_2_for_the_rest_of_the_game() {
            let mut s = cast(false);
            assert_eq!(hand_luck(&s, P1), LUCKY);
            for _ in 0..4 {
                s.end_turn();
            }
            assert_eq!(hand_luck(&s, P1), LUCKY, "it never expires");
            assert_eq!(hand_luck(&s, P2), 0, "its controller's alone");
        }

        #[test]
        fn r7768001_its_death_adds_two_luck_based_cards() {
            for n in 0..6 {
                assert_luck_based(&dies(&format!("vg-105-death-{n}"), false), false);
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7783000_its_cry_gives_lucky_3() {
            let s = cast(true);
            assert_eq!(hand_luck(&s, P1), RADIANT_LUCKY);
        }

        #[test]
        fn r7768001_its_death_adds_two_radiant_ones() {
            for n in 0..6 {
                assert_luck_based(&dies(&format!("vg-105-death-radiant-{n}"), true), true);
            }
        }
    }
}
