//! SPEC §8.16 VG #103 Crystal Hoarder (R5865100, R380, R382, R7773001).
//! An aura on itself (§10.4 layer 5): +PER/+PER for each Spell Damage its controller has, read as the aura is
//! (`spell_damage_before_auras`, R7773001: every source but an aura lending a Unit Spell Damage, which would
//! recurse). Its Cry adds one random non-token card carrying the Crystal-Item tag from the pool's sets (R380,
//! R382); Radiant: made Radiant.

use jackioh_engine::damage::spell_damage_before_auras;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-103";

/// "+1/+1 for each Spell Damage" (Radiant "+2/+2").
const PER: i32 = 1;
const RADIANT_PER: i32 = 2;

fn aura(per: i32) -> AuraHook {
    aura_hook(move |a| {
        let me = a.self_.id.clone();
        let gain = per * spell_damage_before_auras(a.state, a.self_.controller);
        if gain == 0 {
            return vec![];
        }
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| unit.id == me),
            mod_: StatMod {
                attack: Some(gain),
                max_health: Some(gain),
                ..StatMod::default()
            },
        }]
    })
}

fn face(radiant: bool, per: i32) -> Script {
    Script {
        aura: Some(aura(per)),
        cry: Some(hook(move |_ctx| {
            vec![add_random_from_catalog(json_as(json!({
                "query": { "tags": ["Crystal-Item"] },
                "count": 1,
                "radiant": radiant,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, PER),
        radiant: face(true, RADIANT_PER),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::SetName;
    use jackioh_engine::damage::spell_damage_of;

    /// VG #93 Crystal Infusion: Spell Damage +1 from the backrow.
    const INFUSION: &str = "vainglorious-093";

    fn board(radiant: bool, field: Value, backrow: Value) -> Scenario {
        let mut units = vec![json!({ "def": ID, "radiant": radiant, "lane": 1 })];
        units.extend(field.as_array().cloned().unwrap_or_default());
        scenario(json!({
            "p1": { "field": units, "backrow": backrow, "hand": [FILLER], "library": filler(4) },
            "p2": { "field": ["stand-in (1) 1/1 Spell Damage 3"], "hand": [FILLER], "library": filler(4) },
        }))
    }

    /// Its stats with `field` beside it and `backrow` behind it: printed `base` plus `per` for each.
    fn grows(radiant: bool, base: i32, per: i32) {
        let s = board(radiant, json!([]), json!([]));
        assert_eq!(size(&s, &s.unit_at(P1, 1)), (base, base));

        let s = board(
            radiant,
            json!([{ "def": "stand-in (1) 1/1 Spell Damage 2", "lane": 2 }]),
            json!([{ "def": INFUSION, "faceUp": true, "lane": 1 }]),
        );
        assert_eq!(spell_damage_of(s.state(), P1), 3, "Spell Damage 2 and the Infusion's 1");
        let hoarder = s.unit_at(P1, 1);
        assert_eq!(size(&s, &hoarder), (base + 3 * per, base + 3 * per));
    }

    fn cry_adds_a_crystal_item(radiant: bool) {
        for n in 0..6 {
            let _held = preview_sets(&[SetName::Vainglorious]);
            let mut s = scenario(json!({
                "seed": format!("crystal-hoarder-{radiant}-{n}"),
                "p1": { "hand": [card_spec(ID, radiant)], "library": filler(4), "mana": 10 },
                "p2": { "hand": [FILLER], "library": filler(4) },
            }));
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 1);
            let def = card_def(&hand[0].def_id);
            assert!(def.tags.contains(&Tag::CrystalItem) && !def.token, "{}", def.id);
            assert_eq!(hand[0].radiant, radiant, "{}", def.id);
        }
    }

    /// Its Attack and max Health through the layers.
    fn size(s: &Scenario, unit: &CardInstance) -> (i32, i32) {
        let view = s.stats(&unit.id);
        (view.attack, view.max_health)
    }

    mod base {
        use super::*;

        /// R7773001: +1/+1 for each Spell Damage its controller has, the enemy's left out.
        #[test]
        fn r7773001_it_has_1_1_for_each_spell_damage_you_have() {
            grows(false, 2, 1);
        }

        #[test]
        fn its_cry_adds_a_random_crystal_item() {
            cry_adds_a_crystal_item(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7773001_it_has_2_2_for_each_spell_damage_you_have() {
            grows(true, 4, 2);
        }

        #[test]
        fn its_cry_adds_a_random_radiant_crystal_item() {
            cry_adds_a_crystal_item(true);
        }
    }
}
