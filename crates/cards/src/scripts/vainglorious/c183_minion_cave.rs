//! SPEC §8.16 VG #183 Minion Cave (R7776000, R384, R5865100).
//! A Field Spell whose Activate, once a turn, is one `summon_random_minions` (`crate::minions`), Radiant on the
//! Radiant face.

use jackioh_engine::prelude::*;

use crate::minions::summon_random_minions;

pub const ID: &str = "vainglorious-183";

fn face(radiant: bool) -> Script {
    let label = if radiant { "Summon a random Radiant Minion" } else { "Summon a random Minion" };
    let cave = ActivationDecl {
        id: "minion".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| summon_random_minions(ctx, 1, radiant, 0)),
    };
    Script {
        activations: vec![cave],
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
    use super::ID;
    use crate::testing::*;

    const MINIONS: [&str; 4] = ["vainglorious-180-1", "vainglorious-180-2", "vainglorious-180-3", "vainglorious-180-4"];

    fn cave(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "hand": [FILLER],
                "library": filler(4),
            },
            "p2": idle(),
        }))
    }

    fn minions_of(s: &Scenario) -> Vec<CardInstance> {
        active_units_of(s.state(), P1)
            .into_iter()
            .filter(|unit| MINIONS.contains(&unit.def_id.as_str()))
            .cloned()
            .collect()
    }

    #[test]
    fn r7776000_base_its_activate_summons_a_minion_once_a_turn() {
        let mut s = cave(false);
        s.activate(ID, json!({}));
        let summoned = minions_of(&s);
        assert_eq!(summoned.len(), 1);
        assert!(!summoned[0].radiant);
        s.expect_refused(|s| s.activate(ID, json!({})));
    }

    #[test]
    fn r7776000_radiant_its_activate_summons_a_radiant_minion() {
        let mut s = cave(true);
        s.activate(ID, json!({}));
        let summoned = minions_of(&s);
        assert_eq!(summoned.len(), 1);
        assert!(summoned[0].radiant);
    }
}
