//! SPEC §8.16 VG #104 Spell Casting Initiate (R5865100, R7758000, R1180001, R7768000, R380, R74).
//! Cry: a `SpellDamage` player modifier of `SPELL_DAMAGE` (Radiant `RADIANT_SPELL_DAMAGE`) that never
//! expires, sourceless (R1180001), so it outlasts the Initiate. Death: `add_random_from_catalog` of
//! `CARDS` cards from E19's "benefit from Spell Damage" pool (R7768000), each its own draw from the pool's
//! sets (R380); Radiant: each made Radiant (R74).

use jackioh_engine::effects::{AddRandomFromCatalogArgs, add_random_from_catalog};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-104";

/// "Gain Spell Damage +2" for the rest of the game.
const SPELL_DAMAGE: i32 = 2;
/// The Radiant face's "+3".
const RADIANT_SPELL_DAMAGE: i32 = 3;
/// "Add two cards".
const CARDS: i32 = 2;

fn face(radiant: bool) -> Script {
    let amount = if radiant { RADIANT_SPELL_DAMAGE } else { SPELL_DAMAGE };
    Script {
        cry: Some(hook(move |_ctx| {
            vec![add_player_modifier(json_as(json!({
                "mod": { "expiry": { "until": "never" }, "kind": "spellDamage", "amount": amount },
            })))]
        })),
        death: Some(hook(move |_ctx| {
            vec![add_random_from_catalog(AddRandomFromCatalogArgs {
                query: Some(crate::query::benefit_from_spell_damage()),
                count: Some(CARDS),
                radiant: radiant.then_some(true),
                ..AddRandomFromCatalogArgs::default()
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{CARDS, ID, RADIANT_SPELL_DAMAGE, SPELL_DAMAGE};
    use crate::testing::*;
    use jackioh_engine::SetName;
    use jackioh_engine::damage::spell_damage_of;

    /// Kills a 4/4 Initiate (8/8 Radiant) as it attacks.
    const WALL: &str = "stand-in (1) 9/40";

    fn cast(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "vg-104-cry",
            "p1": { "hand": [card_spec(ID, radiant)], "library": filler(4), "mana": 3 },
            "p2": idle(),
        }));
        s.play(ID, json!({}));
        s
    }

    fn dies(seed: &str, radiant: bool) -> Vec<CardInstance> {
        let _held = preview_sets(&[SetName::Vainglorious]);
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

    fn assert_benefit(added: &[CardInstance], radiant: bool) {
        assert_eq!(added.len(), CARDS as usize);
        for card in added {
            let def = card_def(&card.def_id);
            assert!(crate::query::benefits_from_spell_damage(&def), "{}", def.id);
            assert!(!def.token, "{}", def.id);
            assert_eq!(card.radiant, radiant, "{}", def.id);
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r1180001_its_cry_gives_spell_damage_2_for_the_rest_of_the_game() {
            let mut s = cast(false);
            assert_eq!(spell_damage_of(s.state(), P1), SPELL_DAMAGE);
            for _ in 0..4 {
                s.end_turn();
            }
            assert_eq!(spell_damage_of(s.state(), P1), SPELL_DAMAGE, "it never expires");
            assert_eq!(spell_damage_of(s.state(), P2), 0, "its controller's alone");
        }

        #[test]
        fn r7768000_its_death_adds_two_cards_that_benefit_from_spell_damage() {
            for n in 0..6 {
                assert_benefit(&dies(&format!("vg-104-death-{n}"), false), false);
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1180001_its_cry_gives_spell_damage_3() {
            let s = cast(true);
            assert_eq!(spell_damage_of(s.state(), P1), RADIANT_SPELL_DAMAGE);
        }

        #[test]
        fn r7768000_its_death_adds_two_radiant_ones() {
            for n in 0..6 {
                assert_benefit(&dies(&format!("vg-104-death-radiant-{n}"), true), true);
            }
        }
    }
}
