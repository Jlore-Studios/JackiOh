//! SPEC §8.16 VG #89 Eternal Forge (R384, R129).
//! Activate once a turn (R384), no Durability: `add_to_hand` of a fresh #87.1 Reforger, Radiant on the
//! Radiant face; a full hand burns it (§2.4) and the use is spent all the same (R129).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-089";

/// VG #87.1 Reforger.
const REFORGER: &str = "vainglorious-087-1";
const USES: i32 = 1;

fn face(radiant: bool) -> Script {
    let forge = ActivationDecl {
        id: "reforger".to_string(),
        label: if radiant {
            "Add a Radiant Reforger to your hand".to_string()
        } else {
            "Add a Reforger to your hand".to_string()
        },
        uses: ActivationUses::Count(USES),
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
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    /// Always playable, so no turn ends by itself (§2.5).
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
    fn r384_base_adds_a_reforger_once_a_turn_and_again_next_turn() {
        let mut s = forge(false, vec![json!(SPELL)]);
        s.activate(ID, json!({}));
        let made = reforgers(&s);
        assert_eq!(made.len(), 1);
        assert!(!made[0].radiant);
        s.expect_refused(|s| s.activate(ID, json!({})));
        s.end_turn();
        s.end_turn();
        s.activate(ID, json!({}));
        assert_eq!(reforgers(&s).len(), 2);
    }

    #[test]
    fn radiant_adds_a_radiant_reforger() {
        let mut s = forge(true, vec![json!(SPELL)]);
        s.activate(ID, json!({}));
        let made = reforgers(&s);
        assert_eq!(made.len(), 1);
        assert!(made[0].radiant);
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
