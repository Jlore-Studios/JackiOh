//! SPEC §8.14 FvH #116 Plagiarized: Spark Plug, a copy of IA #49 Spark Plug (R2195003, FV4), a card of the
//! Felinors vs Humans set, built by #5235.
//!   Base:    "Rush. When this attacks: Gain {mana} mana this turn." (mana 1)
//!   Radiant: "Rush. When this attacks: Gain {mana} mana this turn." (mana 2)
//!
//! The code was a copy of the IA card's as it stood when the set was founded, not a re-export, so a later IA
//! patch does not move it (R2195003). Its `ID` is its own, so every read of it names this card; it is named
//! `Plagiarized: Spark Plug`, tagged Plagiarized only. Its change from IA #49 since issue #5382 (R5382009):
//! its Death is a "When this attacks" (`when_attacks`, run for the attacker as the attack is declared, the
//! shape of Classic #13 Boots on the Ground's), which gains the declared `mana` for this turn (`gain_mana`,
//! §6.3), which may pass the max (§2.3). Through v0.7.0 it was IA #49's Death (`script_before_5382`,
//! R767000). Rush is the catalog's.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-116";

/// "Gain {mana} mana this turn".
fn spark() -> Hook {
    hook(|ctx| vec![gain_mana(json_as(json!({ "amount": param(&*ctx, "mana") })))])
}

pub fn script() -> CardScripts {
    let base = Script {
        when_attacks: Some(spark()),
        ..Script::default()
    };
    // The same script: the Radiant face's 2 is its declared `mana`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: the scripts through v0.7.0, IA #49's Death (issue #5382). `KEPT_SCRIPTS` folds those replays under
/// it.
pub fn script_before_5382() -> CardScripts {
    let base = Script {
        death: Some(spark()),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// FvH #116 Plagiarized: Spark Plug — SPEC §8.14 row 116; IA #49's tests (SPEC §8.13 row 49), on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    /// A 3/3 wall: the Plug's Rush attack kills the Plug and nothing else.
    const WALL: &str = "stand-in (1) 3/3";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, "core-005"], "library": crate::filler(4) },
            "p2": { "field": [WALL], "hand": ["core-005"], "library": crate::filler(4) },
        }))
    }

    /// Play the Plug and Rush it into the wall; it dies of the hit.
    fn ram(s: &mut Scenario) {
        s.play(ID, json!({ "zone": 1 }));
        let plug = s.unit_at(P1, 1);
        s.attack(&plug, s.unit_at(P2, 1));
        s.expect_in_zone(&plug, "graveyard");
    }

    /// R5382009: its attack gains the mana, once an attack, and its death gains none.
    #[test]
    fn r5382009_each_attack_gains_the_mana_and_its_death_none() {
        for (radiant, gain) in [(false, 1), (true, 2)] {
            let mut s = board(radiant);
            s.expect_mana(P1, 4);
            ram(&mut s);
            s.expect_mana(P1, 4 + gain);
            // A second Plug that destroys nothing: the gain is the attack's, not the death's.
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": ID, "radiant": radiant }], "hand": ["core-005"], "library": crate::filler(4) },
                "p2": { "field": ["stand-in (1) 0/30"], "hand": ["core-005"], "library": crate::filler(4) },
            }));
            let before = s.state().players.p1.mana.current;
            let plug = s.unit_at(P1, 1);
            s.attack(&plug, s.unit_at(P2, 1));
            s.expect_in_zone(&plug, "field");
            assert_eq!(s.state().players.p1.mana.current, before + gain, "radiant {radiant}");
        }
    }

    /// R767000: the script kept for v0.7.0 and before gained the mana on its Death.
    #[test]
    fn r767000_the_kept_script_gains_on_its_death() {
        crate::under_kept(ID, super::script_before_5382(), || {
            let mut s = board(false);
            ram(&mut s);
            s.expect_mana(P1, 5);
        });
    }
}
