//! SPEC §8.16 VG #53 Crystal Bit (R5865900). A Field Spell, Item and Crystal-Item. Spell Damage +1 (Radiant
//! +2) and Durability 1 are catalog keywords. Activate (once a turn, R384): deal `damage` to one declared
//! target, either side, Unit or hero; the hit is Affected by Spell Damage (R5865219), so its controller's
//! Spell Damage, its own included, raises it. Each use spends Durability (R5236000; at 0 to the graveyard,
//! R5236002).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-053";

const USES: i32 = 1;

fn face() -> Script {
    let zap = ActivationDecl {
        id: "zap".to_string(),
        label: "Deal damage".to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![TargetDecl::target(1, 1, json!({ "of": ["unit", "hero"] }))],
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(|ctx| {
            vec![damage(json_as(json!({ "to": { "of": "chosen" }, "amount": param(&*ctx, "damage") })))]
        }),
    };
    Script {
        activations: vec![zap],
        static_flags: Some(json_as(json!({ "affectedBySpellDamage": true }))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = face();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SPELL: &str = "stand-in (1) Spell";
    const FRIEND: &str = "stand-in (1) 4/4";
    const AMPLIFIER: &str = "stand-in (0) 0/1 Spell Damage 1, Temporary";
    /// Starting hero health (§2.1).
    const HERO: i32 = 30;
    const DAMAGE: i32 = 1;
    const SPELL_DAMAGE: i32 = 1;
    const RADIANT_SPELL_DAMAGE: i32 = 2;

    fn lit(radiant: bool, field: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [SPELL],
                "field": field,
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(6),
            },
            "p2": { "hand": [SPELL], "library": filler(6) },
        }))
    }

    fn at_hero(s: &mut Scenario) -> &mut Scenario {
        s.activate(ID, json!({ "targets": pick::hero(P2) }))
    }

    mod base {
        use super::*;

        #[test]
        fn r5865900_its_activate_is_raised_by_its_own_spell_damage() {
            let mut s = lit(false, json!([]));
            at_hero(&mut s);
            s.expect_health(P2, HERO - DAMAGE - SPELL_DAMAGE);
        }

        #[test]
        fn r5865900_other_spell_damage_raises_it_too() {
            let mut s = lit(false, json!([AMPLIFIER]));
            at_hero(&mut s);
            s.expect_health(P2, HERO - DAMAGE - SPELL_DAMAGE - 1);
        }

        #[test]
        fn r5865900_a_friendly_unit_may_be_its_target() {
            let mut s = lit(false, json!([FRIEND]));
            let friend = s.card(FRIEND).clone();
            s.activate(ID, json!({ "targets": pick::instance(&friend) }));
            s.expect_stats(&friend, json!({ "health": 4 - DAMAGE - SPELL_DAMAGE }));
        }

        #[test]
        fn r5236002_its_durability_1_is_spent_by_one_use() {
            let mut s = lit(false, json!([]));
            let bit = s.card(ID).clone();
            at_hero(&mut s);
            s.expect_in_zone(&bit, "graveyard");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865900_its_spell_damage_2_raises_its_hit() {
            let mut s = lit(true, json!([]));
            at_hero(&mut s);
            s.expect_health(P2, HERO - DAMAGE - RADIANT_SPELL_DAMAGE);
        }
    }
}
