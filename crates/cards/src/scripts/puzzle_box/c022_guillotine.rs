//! SPEC §8.17 PB #22 Guillotine (R9689002, R384).
//! Activate once a turn: a declared Unit (R81), its controller's own on the base face, is destroyed, so its Death
//! runs as from any other destroy (§4.5).

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-022";

const USES: i32 = 1;

fn blade(side: &'static str, label: &str) -> Script {
    Script {
        activations: vec![ActivationDecl {
            id: "drop".to_string(),
            label: label.to_string(),
            uses: ActivationUses::Count(USES),
            cost: None,
            targets: vec![TargetDecl::target(1, 1, json!({ "side": side, "of": ["unit"] }))],
            modes: Vec::new(),
            can_activate: None,
            has: None,
            run: hook(|_ctx| vec![destroy(json_as(json!({ "target": { "of": "chosen" } })))]),
        }],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: blade("ally", "Destroy one of your Units"),
        radiant: blade("any", "Destroy a Unit"),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// PB #5 Lever: its Death deals 2 to the enemy hero.
    const LEVER: &str = "puzzlebox-005";

    fn raised(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "field": [LEVER, VANILLA],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "hand": [FILLER],
                "library": filler(2),
            },
            "p2": { "field": [VANILLA], "library": filler(2), "health": 10 },
        }))
    }

    fn drop_on(s: &mut Scenario, player: PlayerId, lane: i32) {
        let blade = s.backrow(P1, 1).expect("the blade");
        let unit = s.unit_at(player, lane);
        s.activate(&blade, pick::targets(pick::instance(&unit)));
    }

    #[test]
    fn r9689002_base_destroys_your_unit_and_its_death_runs() {
        let mut s = raised(false);
        drop_on(&mut s, P1, 1);
        assert!(s.unit(P1, 1).is_none());
        s.expect_health(P2, 8);
    }

    #[test]
    fn r9689002_base_reaches_your_side_alone_and_once_a_turn() {
        let mut s = raised(false);
        let blade = s.backrow(P1, 1).expect("the blade");
        let (mine, theirs) = (s.unit_at(P1, 2), s.unit_at(P2, 1));
        s.expect_refused(|s| s.activate(&blade, pick::targets(pick::instance(&theirs))));
        drop_on(&mut s, P1, 1);
        s.expect_refused(|s| s.activate(&blade, pick::targets(pick::instance(&mine))));
    }

    #[test]
    fn radiant_reaches_either_side() {
        let mut s = raised(true);
        drop_on(&mut s, P2, 1);
        assert!(s.unit(P2, 1).is_none());
    }
}
