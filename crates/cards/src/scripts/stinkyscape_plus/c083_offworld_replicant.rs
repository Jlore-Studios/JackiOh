//! SPEC §8.12 S+ #83 Offworld Replicant (R1420, R3535000, R57, R7619000).
//! Stack is the catalog's keyword (§3.2): played onto an occupied unit zone it tops the pile (R13). "When
//! this is Stacked on something" is read as it is played (`cry`, R1): the zone it tops holds a card beneath
//! it (`zones::beneath_at`). Then `add_to_hand` of a fresh copy on this one's face, Radiant for a Radiant one
//! (R3541001), carrying none of this card's buffs or damage; a full hand adds none. The copy in hand answers
//! only when it is Stacked in its turn.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-083";

/// R3541001: "Add a copy of this to your hand", a fresh card of this one's face, when it tops a pile.
fn copy_to_hand_when_stacked() -> Hook {
    hook(|ctx| {
        let stacked = ctx.live_self().is_some_and(|me| {
            slot_of(ctx.state, me).is_some_and(|slot| !beneath_at(ctx.state, slot).is_empty())
        });
        if !stacked {
            return vec![];
        }
        let mut args = json!({ "defId": ID });
        if ctx.radiant {
            args["radiant"] = json!(true);
        }
        vec![add_to_hand(json_as(args))]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(copy_to_hand_when_stacked()),
        ..Script::default()
    };
    // Same script: its copy is Radiant on the Radiant face (`ctx.radiant`).
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use super::ID;
    use jackioh_engine::prelude::*;


    fn stacked_on_something() -> HasHook {
        read_hook(|a| slot_of(a.state, a.self_).is_some_and(|slot| !beneath_at(a.state, slot).is_empty()))
    }

    /// R3541001: "Add a copy of this to your hand", a fresh card of this one's face.
    fn copy_to_hand() -> Hook {
        hook(|ctx| {
            let mut args = json!({ "defId": ID });
            if ctx.radiant {
                args["radiant"] = json!(true);
            }
            vec![add_to_hand(json_as(args))]
        })
    }

    pub fn script() -> CardScripts {
        let base = Script {
            evolves_when: Some(stacked_on_something()),
            evolve: Some(copy_to_hand()),
            ..Script::default()
        };
        // Same script: its copy is Radiant on the Radiant face (`ctx.radiant`).
        let radiant = base.clone();
        CardScripts { base, radiant }
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn copies_in_hand(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id == ID).collect()
    }

    fn stack_onto_a_unit(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "mana": 10,
                "hand": [card_spec(ID, radiant), VANILLA],
                "field": [VANILLA],
                "library": crate::filler(4),
            },
            "p2": { "library": crate::filler(4) },
        }));
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    mod base {
        use super::*;

        #[test]
        fn r3541001_stacked_replicant_adds_its_faces_copy_to_hand() {
            let s = stack_onto_a_unit(false);
            let replicant = s.unit_at(P1, 1);
            assert_eq!(replicant.def_id, ID);
            assert_eq!(s.stats(&replicant).attack, 6);
            let copies = copies_in_hand(&s);
            assert_eq!(copies.len(), 1, "one copy joins the hand");
            assert!(!copies[0].radiant, "on the face it shows");
            assert!(
                s.card(&copies[0]).tuning.is_none(),
                "fresh: it carries nothing of this one"
            );
            assert!(s.state().pending.is_none(), "it opens no prompt");
        }

        #[test]
        fn played_onto_an_empty_zone_it_adds_nothing() {
            let mut s = scenario(json!({
                "p1": { "mana": 10, "hand": [ID, VANILLA], "library": crate::filler(4) },
                "p2": { "library": crate::filler(4) },
            }));
            s.play(ID, json!({}));
            assert_eq!(s.unit_at(P1, 1).def_id, ID, "it lands on an empty zone");
            assert!(copies_in_hand(&s).is_empty());
        }

        #[test]
        fn a_second_turn_adds_no_second_copy() {
            let mut s = stack_onto_a_unit(false);
            s.end_turn();
            s.end_turn();
            assert_eq!(copies_in_hand(&s).len(), 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3541001_stacked_radiant_replicant_adds_a_radiant_copy() {
            let mut s = stack_onto_a_unit(true);
            let replicant = s.unit_at(P1, 1);
            s.expect_stats(&replicant, json!({ "attack": 12, "health": 12 }));
            let copies = copies_in_hand(&s);
            assert_eq!(copies.len(), 1);
            assert!(copies[0].radiant, "a Radiant Replicant adds a Radiant copy");
        }
    }
}
