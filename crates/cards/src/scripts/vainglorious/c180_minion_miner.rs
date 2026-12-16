//! SPEC §8.16 VG #180 Minion Miner (R7776000, R7776001, R384, R5865100).
//! Its aura is `minion_aura` (`crate::minions`). The Activate summons one random Minion (`summon_random_minions`):
//! once a turn on the base face, twice a turn (Activate 2) on the Radiant face, whose roll takes 1 more luck.

use jackioh_engine::prelude::*;

use crate::minions::{minion_aura, summon_random_minions};

pub const ID: &str = "vainglorious-180";

/// The Radiant face's "Lucky 1" on its Activate's roll.
const RADIANT_LUCKY: i32 = 1;
/// The Radiant face's "Activate 2".
const RADIANT_USES: i32 = 2;

fn face(radiant: bool) -> Script {
    let (uses, lucky, label) = if radiant {
        (RADIANT_USES, RADIANT_LUCKY, "Summon a random Minion with Lucky 1")
    } else {
        (1, 0, "Summon a random Minion")
    };
    let mine = ActivationDecl {
        id: "minion".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| summon_random_minions(ctx, 1, false, lucky)),
    };
    Script {
        aura: Some(minion_aura(false)),
        activations: vec![mine],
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
    use super::{ID, RADIANT_USES};
    use crate::testing::*;

    const MINIONS: [&str; 4] = ["vainglorious-180-1", "vainglorious-180-2", "vainglorious-180-3", "vainglorious-180-4"];
    const CAPTAIN: &str = "vainglorious-180-4";
    const BODY: &str = "stand-in (1) 1/1";
    const TRAP: &str = "stand-in (1) Trap";

    fn miner(radiant: bool, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "field": [{ "def": ID, "radiant": radiant }], "hand": [FILLER], "library": filler(4), "mana": 10 },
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

    fn buff(radiant: bool) -> i32 {
        let def = card_def(ID);
        let param = def.params.as_ref().and_then(|params| params.iter().find(|p| p.key == "buff")).expect("buff");
        if radiant { param.radiant } else { param.base }
    }

    #[test]
    fn r7776000_base_its_activate_summons_one_minion_once_a_turn() {
        let mut s = miner(false, "miner-base");
        s.activate(ID, json!({}));
        let summoned = minions_of(&s);
        assert_eq!(summoned.len(), 1);
        assert!(!summoned[0].radiant, "a base Minion");
        s.expect_refused(|s| s.activate(ID, json!({})));
        s.end_turn();
        s.end_turn();
        s.activate(ID, json!({}));
        assert_eq!(minions_of(&s).len(), 2, "again next turn");
    }

    #[test]
    fn r7776000_radiant_activates_twice_a_turn() {
        let mut s = miner(true, "miner-radiant");
        for _ in 0..RADIANT_USES {
            s.activate(ID, json!({}));
        }
        assert_eq!(minions_of(&s).len(), 2);
        s.expect_refused(|s| s.activate(ID, json!({})));
    }

    /// R7776000: Lucky 1 keeps the rarer of two rolls, so the Radiant face's summons are a Captain more often.
    #[test]
    fn r7776000_radiant_lucky_1_rolls_the_captain_more_often() {
        let captains = |radiant: bool| {
            (0..200)
                .filter(|n| {
                    let mut s = miner(radiant, &format!("miner-luck-{n}"));
                    s.activate(ID, json!({}));
                    minions_of(&s).iter().any(|unit| unit.def_id == CAPTAIN)
                })
                .count()
        };
        let (base, radiant) = (captains(false), captains(true));
        assert!(radiant > base, "Lucky 1 favours the Captain: {radiant} against {base}");
    }

    #[test]
    fn r7776001_its_aura_gives_its_minions_alone_the_buff() {
        for radiant in [false, true] {
            let s = scenario(json!({
                "p1": { "field": [{ "def": ID, "radiant": radiant }, MINIONS[0], BODY], "hand": [FILLER], "library": filler(4) },
                "p2": { "field": [MINIONS[0]], "hand": [FILLER], "library": filler(4) },
            }));
            let stats = |player: PlayerId, lane: i32| {
                let view = s.stats(&s.unit(player, lane).expect("a unit").id);
                (view.attack, view.health)
            };
            let printed = card_def(MINIONS[0]);
            let (attack, health) = (printed.base.attack.unwrap_or(0), printed.base.health.unwrap_or(0));
            let buff = buff(radiant);
            assert_eq!(stats(P1, 2), (attack + buff, health + buff), "its Minion");
            assert_eq!(stats(P1, 3), (1, 1), "not a Minion");
            assert_eq!(stats(P2, 1), (attack, health), "the enemy's Minion");
        }
    }

    /// R7776000: the Minions are Flexible, so with the unit row full one lands in the backrow, and with both rows
    /// full none is summoned.
    #[test]
    fn r7776000_into_a_full_unit_row_it_lands_in_the_backrow_and_with_both_full_none() {
        let mut s = scenario(json!({
            "p1": { "field": [ID, BODY, BODY, BODY, BODY], "hand": [FILLER], "library": filler(4) },
            "p2": idle(),
        }));
        s.activate(ID, json!({}));
        let landed: Vec<CardInstance> = units_on_field_of(s.state(), P1)
            .into_iter()
            .filter(|unit| MINIONS.contains(&unit.def_id.as_str()))
            .cloned()
            .collect();
        assert_eq!(landed.len(), 1);
        assert!(stands_in_backrow(s.state(), &landed[0]), "the backrow");

        let mut s = scenario(json!({
            "p1": {
                "field": [ID, BODY, BODY, BODY, BODY],
                "backrow": [TRAP, TRAP, TRAP, TRAP, TRAP],
                "hand": [FILLER],
                "library": filler(4),
            },
            "p2": idle(),
        }));
        s.activate(ID, json!({}));
        assert!(units_on_field_of(s.state(), P1).iter().all(|unit| !MINIONS.contains(&unit.def_id.as_str())));
    }
}
