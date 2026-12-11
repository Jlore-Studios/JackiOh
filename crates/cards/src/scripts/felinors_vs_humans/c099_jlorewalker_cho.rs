//! SPEC §8.14 FvH #99 Jlorewalker Cho (R57, R70, R316, R2179002, R5238004, R5260001, R5382015, R767000).
//! A trigger on `cardPlayed` for either player whose played type (`played_type_of`) is Spell, a Cast
//! included (R70); a cast on draw is no play (R2179002), so its own copies never feed it. R5260001:
//! `shuffle_into` its controller's deck of the Spell's definition with `copy_of` the played card (R57, a
//! full deck refusing it, R316) and `enchantments` Cast on draw (R5238004): a fresh copy, carrying the
//! played card's Radiant flag on the base face and Radiant on the Radiant face, never its buffs.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-099";

const COPIES: i32 = 1;

/// A play or cast of a Spell, either side's, never a cast on draw.
fn a_spell_was_cast(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    matches!(event, GameEvent::CardPlayed { .. })
        && !cast_on_draw_event(event)
        && played_type_of(ctx.state, event) == Some(CardType::Spell)
}

fn cho(radiant: bool) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("jlorewalker-cho", &[GameEventType::CardPlayed], move |ctx, event| {
                let GameEvent::CardPlayed { instance_id, def_id, .. } = event else {
                    return vec![];
                };
                // R57: a copy keeps the played card's Radiant flag; the Radiant face's is Radiant.
                let copied_radiant = find_instance(ctx.state, instance_id).is_some_and(|card| card.radiant);
                vec![shuffle_into(json_as(json!({
                    "defId": def_id,
                    "count": COPIES,
                    "player": "self",
                    "radiant": radiant || copied_radiant,
                    "copyOf": instance_id,
                    "enchantments": [{ "kind": "castOnDraw" }],
                })))]
            })
            .with_when(a_spell_was_cast),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: cho(false),
        radiant: cho(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const SPELL: &str = "stand-in (0) Spell";
    const UNIT: &str = "stand-in (0) 1/1";

    /// p1's library copies of `def_id`: each one's Radiant flag and whether it casts on draw.
    fn copies(s: &Scenario, def_id: &str) -> Vec<(bool, bool)> {
        s.pile(P1, "library")
            .into_iter()
            .filter(|card| card.def_id == def_id)
            .map(|card| {
                let casts = card
                    .enchantments
                    .iter()
                    .flatten()
                    .any(|enchantment| matches!(enchantment, Enchantment::CastOnDraw));
                (card.radiant, casts)
            })
            .collect()
    }

    /// p1's Cho on the field over an empty deck; each side holds `hand`; `active` takes the turn.
    fn cho_out(radiant: bool, hand: Value, active: &str) -> Scenario {
        let mut s = weapon_board(
            "fvh099",
            json!({
                "field": [{ "def": ID, "radiant": radiant }],
                "hand": hand.clone(),
                "library": [],
                "mana": 10,
            }),
            json!({ "hand": hand, "mana": 10 }),
        );
        if active == "p2" {
            s.end_turn();
        }
        s
    }

    /// C+ #21 Whirlwind, which FvH #110 Lord Jakrov's Death casts (R70).
    const WHIRLWIND: &str = "classicplus-021";
    const JAKROV: &str = "felinorsvshumans-110";

    /// R70: a Spell cast, not played from the hand, is copied too, Radiant on the Radiant face.
    fn a_cast_spell_is_copied(radiant: bool) {
        let mut s = weapon_board(
            "fvh099-cast",
            json!({
                "field": [{ "def": ID, "radiant": radiant }, JAKROV],
                "hand": [HIT_JOB],
                "library": [],
                "mana": 10,
            }),
            json!({ "hand": [SPELL], "mana": 10 }),
        );
        let jakrov = s.unit_at(P1, 2);
        s.play(HIT_JOB, pick::targets(pick::instance(&jakrov)));
        s.expect_in_zone(&jakrov, "graveyard");
        assert_eq!(
            copies(&s, WHIRLWIND),
            [(radiant, true)],
            "Jakrov's Death cast a Whirlwind"
        );
        assert_eq!(copies(&s, HIT_JOB), [(radiant, true)]);
    }

    /// Two Chos each shuffle a copy of the one Spell.
    fn two_chos_make_two_copies(radiant: bool) {
        let cho = json!({ "def": ID, "radiant": radiant });
        let mut s = weapon_board(
            "fvh099-two",
            json!({ "field": [cho.clone(), cho], "hand": [SPELL], "library": [], "mana": 10 }),
            json!({ "hand": [SPELL], "mana": 10 }),
        );
        s.play(SPELL, json!({}));
        assert_eq!(copies(&s, SPELL), [(radiant, true), (radiant, true)]);
    }

    mod base {
        use super::*;

        #[test]
        fn r70_a_cast_spell_is_copied() {
            a_cast_spell_is_copied(false);
        }

        #[test]
        fn two_chos_each_shuffle_a_copy() {
            two_chos_make_two_copies(false);
        }

        #[test]
        fn r5260001_your_spell_shuffles_a_copy_with_cast_on_draw_into_your_deck() {
            let mut s = cho_out(false, json!([SPELL]), "p1");
            s.play(SPELL, json!({}));
            assert_eq!(copies(&s, SPELL), [(false, true)]);
        }

        #[test]
        fn r5260001_the_opponents_spell_shuffles_a_copy_into_your_deck() {
            let mut s = cho_out(false, json!([SPELL]), "p2");
            let library = s.pile(P1, "library").len();
            s.play(SPELL, json!({}));
            assert_eq!(copies(&s, SPELL), [(false, true)]);
            assert_eq!(s.pile(P1, "library").len(), library + 1);
            assert!(s.pile(P2, "library").iter().all(|card| card.def_id != SPELL));
        }

        #[test]
        fn a_unit_played_shuffles_nothing() {
            let mut s = cho_out(false, json!([UNIT]), "p1");
            s.play(UNIT, json!({}));
            assert!(s.pile(P1, "library").is_empty());
        }

        #[test]
        fn r5260001_a_copy_of_a_radiant_spell_is_radiant() {
            let mut s = cho_out(false, json!([{ "def": SPELL, "radiant": true }]), "p1");
            s.play(SPELL, json!({}));
            assert_eq!(copies(&s, SPELL), [(true, true)]);
        }

        #[test]
        fn r2179002_a_copy_cast_on_draw_shuffles_no_new_copy() {
            let mut s = cho_out(false, json!([SPELL]), "p1");
            s.play(SPELL, json!({}));
            assert_eq!(copies(&s, SPELL), [(false, true)]);
            // The copy is p1's whole deck: the next draw casts it, feeding Cho nothing.
            s.start_turn();
            assert_eq!(s.last_count("drawn"), 1);
            assert!(copies(&s, SPELL).is_empty());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r70_a_cast_spell_is_copied_radiant() {
            a_cast_spell_is_copied(true);
        }

        #[test]
        fn two_chos_make_two_radiant_copies() {
            two_chos_make_two_copies(true);
        }

        #[test]
        fn r5260001_your_spell_shuffles_a_radiant_copy_with_cast_on_draw_into_your_deck() {
            let mut s = cho_out(true, json!([SPELL]), "p1");
            s.play(SPELL, json!({}));
            assert_eq!(copies(&s, SPELL), [(true, true)]);
        }

        #[test]
        fn r5260001_the_opponents_spell_shuffles_a_radiant_copy_into_your_deck() {
            let mut s = cho_out(true, json!([SPELL]), "p2");
            s.play(SPELL, json!({}));
            assert_eq!(copies(&s, SPELL), [(true, true)]);
        }
    }
}
