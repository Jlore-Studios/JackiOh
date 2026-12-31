//! SPEC §8.16 VG #89 Eternal Forge (R384, R129, R9994002).
//! Activate, once a turn (R384, R10343003; twice from #10232 to #10343, `script_before_10343`, once from #9994 to
//! #10232, `script_before_10232`, R767000): `add_to_hand` of a #87.1 Reforger; a full hand burns it (R129).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-089";

const REFORGER: &str = "vainglorious-087-1";
const USES: i32 = 1;
const USES_BEFORE_10343: i32 = 2;
const USES_BEFORE_10232: i32 = 1;
const USES_BEFORE_9994: i32 = 2;
const USES_BEFORE_9686: i32 = 1;

fn face(radiant: bool, uses: i32) -> Script {
    let forge = ActivationDecl {
        id: "reforger".to_string(),
        label: if radiant {
            "Add a Radiant Reforger to your hand".to_string()
        } else {
            "Add a Reforger to your hand".to_string()
        },
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| vec![add_to_hand(json_as(json!({ "defId": REFORGER, "radiant": radiant })))]),
    };
    Script {
        activations: vec![forge],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, USES),
        radiant: face(true, USES),
    }
}

pub fn script_before_10343() -> CardScripts {
    CardScripts {
        base: face(false, USES_BEFORE_10343),
        radiant: face(true, USES_BEFORE_10343),
    }
}

pub fn script_before_10232() -> CardScripts {
    CardScripts {
        base: face(false, USES_BEFORE_10232),
        radiant: face(true, USES_BEFORE_10232),
    }
}

pub fn script_before_9994() -> CardScripts {
    CardScripts {
        base: face(false, USES_BEFORE_9994),
        radiant: face(true, USES_BEFORE_9994),
    }
}

pub fn script_before_9686() -> CardScripts {
    CardScripts {
        base: face(false, USES_BEFORE_9686),
        radiant: face(true, USES_BEFORE_9686),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SPELL: &str = "stand-in (1) Spell";

    fn forge(radiant: bool, hand: Vec<Value>) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": hand,
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(6),
            },
            "p2": { "hand": [SPELL], "library": filler(6) },
        }))
    }

    fn reforgers(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id == REFORGER).collect()
    }

    #[test]
    fn declares_no_tuned_numbers() {
        assert!(crate::card_def(ID).params.is_none());
    }

    #[test]
    fn r9994002_it_adds_a_reforger_once_a_turn_on_either_face() {
        adds_a_turn(1);
        crate::under_kept(ID, script_before_10343(), || adds_a_turn(2));
        crate::under_kept(ID, script_before_10232(), || adds_a_turn(1));
    }

    fn adds_a_turn(uses: usize) {
        for radiant in [false, true] {
            let mut s = forge(radiant, vec![json!(SPELL)]);
            for used in 1..=uses {
                s.activate(ID, json!({}));
                assert_eq!(reforgers(&s).len(), used);
            }
            assert!(reforgers(&s).iter().all(|card| card.radiant == radiant));
            s.expect_refused(|s| s.activate(ID, json!({})));
            s.end_turn();
            s.end_turn();
            s.activate(ID, json!({}));
            assert_eq!(reforgers(&s).len(), uses + 1);
        }
    }

    #[test]
    fn r384_base_adds_a_reforger_twice_a_turn_and_again_next_turn() {
        crate::under_kept(ID, script_before_9994(), || {
            let mut s = forge(false, vec![json!(SPELL)]);
            s.activate(ID, json!({}));
            s.activate(ID, json!({}));
            let made = reforgers(&s);
            assert_eq!(made.len(), 2);
            assert!(made.iter().all(|card| !card.radiant));
            s.expect_refused(|s| s.activate(ID, json!({})));
            s.end_turn();
            s.end_turn();
            s.activate(ID, json!({}));
            assert_eq!(reforgers(&s).len(), 3);
        });
    }

    #[test]
    fn r767000_before_9686_it_was_used_once_a_turn() {
        crate::under_kept(ID, script_before_9686(), || {
            let mut s = forge(false, vec![json!(SPELL)]);
            s.activate(ID, json!({}));
            s.expect_refused(|s| s.activate(ID, json!({})));
        });
    }

    #[test]
    fn radiant_adds_a_radiant_reforger_twice_a_turn() {
        crate::under_kept(ID, script_before_9994(), || {
            let mut s = forge(true, vec![json!(SPELL)]);
            s.activate(ID, json!({}));
            s.activate(ID, json!({}));
            let made = reforgers(&s);
            assert_eq!(made.len(), 2);
            assert!(made.iter().all(|card| card.radiant));
            s.expect_refused(|s| s.activate(ID, json!({})));
        });
    }

    #[test]
    fn r129_a_full_hand_burns_the_reforger_and_the_use_is_spent() {
        let hand: Vec<Value> = (0..HAND_CAP).map(|_| json!(SPELL)).collect();
        let mut s = forge(false, hand);
        s.activate(ID, json!({}));
        assert!(reforgers(&s).is_empty());
        assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
        s.expect_refused(|s| s.activate(ID, json!({})));
    }
}
