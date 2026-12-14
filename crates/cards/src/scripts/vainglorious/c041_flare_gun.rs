//! SPEC §8.16 VG #41 Flare Gun (R384, R453, R70).
//! Activate once a turn (R384), no Durability: `cast_new` of #31 VG Flare (R453), its Radiant face on the
//! Radiant face. A cast is no play (R70): it costs nothing, and the Flare's Refresh on the Radiant face still
//! gives back up to its amount of spent mana (R364).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-041";

/// VG #31 VG Flare.
const FLARE: &str = "vainglorious-031";
const USES: i32 = 1;

fn face(radiant: bool) -> Script {
    let fire = ActivationDecl {
        id: "flare".to_string(),
        label: if radiant {
            "Cast a Radiant VG Flare".to_string()
        } else {
            "Cast VG Flare".to_string()
        },
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| vec![cast_new(json_as(json!({ "def": FLARE, "radiant": radiant })))]),
    };
    Script {
        activations: vec![fire],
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

    const SPELL: &str = "stand-in (1) Spell";
    const TRAP: &str = "stand-in (1) Trap";

    fn gun(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [SPELL],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }, { "def": TRAP, "faceUp": false }],
                "library": filler(6),
            },
            "p2": {
                "hand": [SPELL, SPELL],
                "backrow": [{ "def": TRAP, "faceUp": false }],
                "library": filler(6),
            },
        }))
    }

    #[test]
    fn declares_no_tuned_numbers() {
        assert!(crate::card_def(ID).params.is_none());
    }

    #[test]
    fn r384_r453_base_casts_vg_flare_once_a_turn() {
        let mut s = gun(false);
        let mana = unspent_mana_of(s.state(), P1);
        s.activate(ID, json!({}));
        assert!(face_down_cards(s.state(), P1).is_empty(), "the base Flare takes its caster's Trap too");
        assert!(face_down_cards(s.state(), P2).is_empty());
        assert_eq!(revealed_hand_of(s.state(), P2).len(), 2);
        assert_eq!(s.hand(P1).len(), 2, "the Spell and one draw");
        assert_eq!(unspent_mana_of(s.state(), P1), mana, "a cast costs nothing");
        s.expect_in_zone(ID, "field");
        s.expect_refused(|s| s.activate(ID, json!({})));
    }

    #[test]
    fn radiant_casts_a_radiant_vg_flare() {
        let mut s = gun(true);
        s.activate(ID, json!({}));
        assert_eq!(face_down_cards(s.state(), P1).len(), 1, "the Radiant Flare spares its caster's Trap");
        assert!(face_down_cards(s.state(), P2).is_empty());
        assert_eq!(s.hand(P1).len(), 3, "the Spell and two draws");
    }
}
