//! SPEC §8.16 VG #188 Ghostwing (R5865100, R42, R89, R361).
//! Death: the Unit credited with destroying it (R42's killer, `killer_of`) becomes Radiant; none when no
//! Unit's hit killed it. Its lane-bound play (lane 2 or 4) waits on engine F's E24 (#7770). One script
//! serves both faces: Rush and the stats are catalog data.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-188";

fn death() -> Hook {
    hook(|ctx| {
        let Some(killer) = killer_of(ctx.state, ctx.self_.as_ref()) else {
            return vec![];
        };
        vec![set_radiant(json_as(json!({ "instanceId": killer.id })))]
    })
}

fn ghostwing() -> Script {
    Script {
        death: Some(death()),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: ghostwing(),
        radiant: ghostwing(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const KILLER: &str = "stand-in (1) 9/20 Flying";

    /// p1's Ghostwing (`radiant` its face) in lane 2, p2's `theirs` in lane 1.
    fn board(radiant: bool, theirs: Value) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "ghostwing",
            "p1": {
                "field": [{ "def": VANILLA, "lane": 1 }, { "def": ID, "radiant": radiant, "lane": 2 }],
                "hand": [FILLER],
                "library": crate::filler(4),
            },
            "p2": { "field": theirs, "hand": [FILLER, HIT_JOB], "library": crate::filler(4), "mana": 10 },
        }));
        s.end_turn();
        s
    }

    fn ghostwing_dies_to_an_attack_and_its_killer_turns_radiant(radiant: bool) {
        let mut s = board(radiant, json!([{ "def": KILLER, "lane": 1 }]));
        let killer = s.unit_at(P2, 1).id;
        let wing = s.card(ID).id.clone();
        assert!(!s.card(killer.as_str()).radiant);
        s.attack(killer.as_str(), wing.as_str());
        s.expect_in_zone(wing.as_str(), "graveyard");
        assert!(s.card(killer.as_str()).radiant);
    }

    #[test]
    fn base_its_killer_becomes_radiant() {
        ghostwing_dies_to_an_attack_and_its_killer_turns_radiant(false);
    }

    #[test]
    fn radiant_its_killer_becomes_radiant() {
        ghostwing_dies_to_an_attack_and_its_killer_turns_radiant(true);
    }

    /// R42: a destroy effect credits no Unit, so nothing becomes Radiant.
    #[test]
    fn r42_a_destroy_spell_credits_no_unit_and_makes_nothing_radiant() {
        let mut s = board(false, json!([{ "def": KILLER, "lane": 1 }]));
        let killer = s.unit_at(P2, 1).id;
        let wing = s.card(ID).id.clone();
        s.play(
            HIT_JOB,
            json!({ "targets": [{ "pick": "instance", "instanceId": wing }] }),
        );
        s.expect_in_zone(wing.as_str(), "graveyard");
        assert!(!s.card(killer.as_str()).radiant);
    }
}
