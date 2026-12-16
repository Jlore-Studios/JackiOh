//! SPEC §8.16 VG #185 Armory (R7776006, R7776000, R5865100).
//! Aura: its controller's Units, itself included, have Armor `armor` (§10.4 layer 5, summed with every other
//! Armor). Death: one random Minion (`summon_random_minions`), Radiant on the Radiant face. The two Immune lines
//! are E30's (#7772) and join this script when that piece lands.

use jackioh_engine::prelude::*;

use crate::minions::summon_random_minions;

pub const ID: &str = "vainglorious-185";

/// R7776006: Armor `armor` on its controller's Units in their units row or standing in a backrow.
fn armor_aura() -> AuraHook {
    aura_hook(|args| {
        let armor = param(&args, "armor");
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| {
                unit.controller == args.self_.controller && in_units_row_or_standing(args.state, unit)
            }),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Armor { n: armor }]),
                ..StatMod::default()
            },
        }]
    })
}

fn face(radiant: bool) -> Script {
    Script {
        aura: Some(armor_aura()),
        death: Some(hook(move |ctx| summon_random_minions(ctx, 1, radiant, 0))),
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
    const BODY: &str = "stand-in (1) 1/1";
    const ARMORED: &str = "stand-in (1) 1/1 Armor 1";

    fn armor_of(s: &Scenario, player: PlayerId, lane: i32) -> i32 {
        let unit = s.unit(player, lane).expect("a unit");
        s.stats(&unit.id)
            .keywords
            .iter()
            .map(|keyword| match keyword {
                Keyword::Armor { n } => *n,
                _ => 0,
            })
            .sum()
    }

    #[test]
    fn r7776006_its_aura_gives_its_controllers_units_and_itself_the_armor() {
        for (radiant, armor) in [(false, 2), (true, 4)] {
            let s = scenario(json!({
                "p1": { "field": [{ "def": ID, "radiant": radiant }, BODY, ARMORED], "hand": [FILLER], "library": filler(4) },
                "p2": { "field": [BODY], "hand": [FILLER], "library": filler(4) },
            }));
            assert_eq!(armor_of(&s, P1, 1), armor, "itself");
            assert_eq!(armor_of(&s, P1, 2), armor);
            assert_eq!(armor_of(&s, P1, 3), armor + 1, "summed with printed Armor");
            assert_eq!(armor_of(&s, P2, 1), 0, "not the enemy's");
        }
    }

    #[test]
    fn r7776006_two_armories_add_their_armor() {
        let s = scenario(json!({
            "p1": { "field": [ID, ID, BODY], "hand": [FILLER], "library": filler(4) },
            "p2": idle(),
        }));
        assert_eq!(armor_of(&s, P1, 3), 4);
    }

    #[test]
    fn r7776000_its_death_summons_a_random_minion() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [HIT_JOB], "library": filler(4), "mana": 10 },
                "p2": { "field": [{ "def": ID, "radiant": radiant }], "hand": [FILLER], "library": filler(4) },
            }));
            let armory = s.card(ID).clone();
            s.play(HIT_JOB, pick::targets(pick::instance(&armory)));
            let minions: Vec<CardInstance> = units_on_field_of(s.state(), P2)
                .into_iter()
                .filter(|unit| MINIONS.contains(&unit.def_id.as_str()))
                .cloned()
                .collect();
            assert_eq!(minions.len(), 1);
            assert_eq!(minions[0].radiant, radiant);
        }
    }
}
