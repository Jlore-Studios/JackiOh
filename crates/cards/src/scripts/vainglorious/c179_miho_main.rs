//! SPEC §8.16 VG #179 Miho Main (R5865100, R7758000, R7760010, R7760011, R7782001; §6.3, R129, R380).
//! Disciple of #38 Miho. Cry: while its controller has a Mighty Miho (`heroic_mighty`), a random non-token Unit
//! of the pool's sets summoned Dormant (`summon_random_with`'s `dormantTurns`; Radiant: Radiant); her alternate
//! skin is a look only. Else Miho through `addWherever` (Radiant: Radiant) and a #19 Minion's Foot summoned.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-179";

const MIHO: &str = "vainglorious-038";
const MINIONS_FOOT: &str = "vainglorious-019";
/// R7782001: the turns the Mighty branch's Unit sleeps, waking at the start of its controller's next turn.
const DORMANT_TURNS: i32 = 1;

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            if heroic_mighty(ctx.state, ctx.controller, MIHO) {
                return vec![summon_random_with(json_as(json!({
                    "query": { "type": "Unit" },
                    "radiant": radiant,
                    "dormantTurns": DORMANT_TURNS,
                })))];
            }
            vec![
                add_wherever(AddWhereverArgs { def_id: MIHO.to_string(), radiant: radiant.then_some(true) }),
                summon(json_as(json!({ "defId": MINIONS_FOOT }))),
            ]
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
    use crate::mark_mighty;
    use crate::testing::*;

    use super::{DORMANT_TURNS, ID, MIHO, MINIONS_FOOT};

    fn board(radiant: bool, hand: Value) -> Scenario {
        let _preview = preview_sets(&[SetName::Vainglorious]);
        let mut cards = vec![json!({ "def": ID, "radiant": radiant })];
        cards.extend(hand.as_array().cloned().unwrap_or_default());
        scenario(json!({
            "seed": "miho-main",
            "p1": { "hand": cards, "mana": 10, "library": filler(4) },
            "p2": { "library": filler(4) },
        }))
    }

    fn adds_miho_and_a_foot(radiant: bool) {
        let mut s = board(radiant, json!([]));
        s.play(ID, json!({}));
        let hand = s.hand(P1);
        assert_eq!(def_ids(&hand), vec![MIHO.to_string()]);
        assert_eq!(hand[0].radiant, radiant);
        let backrow: Vec<String> = s.state().players[P1].backrow.iter().flatten().map(|c| c.def_id.clone()).collect();
        assert_eq!(backrow, vec![MINIONS_FOOT.to_string()]);
    }

    fn mighty_summons_a_dormant_unit(radiant: bool) {
        let mut s = board(radiant, json!([{ "def": MIHO }]));
        mark_mighty(&mut s, P1, MIHO);
        s.play(ID, json!({}));
        assert_eq!(def_ids(&s.hand(P1)), vec![MIHO.to_string()], "no Miho added");
        assert!(s.state().players[P1].backrow.iter().all(Option::is_none), "no Minion's Foot");
        let summoned: Vec<&CardInstance> = s.state().players[P1]
            .units
            .iter()
            .flatten()
            .filter_map(|pile| pile.last())
            .filter(|card| card.def_id != ID)
            .collect();
        assert_eq!(summoned.len(), 1, "one Unit summoned beside her");
        let unit = summoned[0];
        assert_eq!(unit.slumber.as_ref().and_then(|slumber| slumber.turns), Some(DORMANT_TURNS));
        assert_eq!(unit.radiant, radiant);
        assert!(!card_def(&unit.def_id).token);
    }

    mod base {
        use super::*;

        /// R7760011: Miho to hand and a Minion's Foot.
        #[test]
        fn r7782001_adds_miho_and_summons_a_minions_foot() {
            adds_miho_and_a_foot(false);
        }

        /// R7782001: with Miho Mighty, a random Unit summoned Dormant instead.
        #[test]
        fn r7782001_mighty_summons_a_random_dormant_unit() {
            mighty_summons_a_dormant_unit(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7782001_adds_a_radiant_miho_and_a_minions_foot() {
            adds_miho_and_a_foot(true);
        }

        #[test]
        fn r7782001_mighty_summons_a_random_radiant_dormant_unit() {
            mighty_summons_a_dormant_unit(true);
        }
    }
}
