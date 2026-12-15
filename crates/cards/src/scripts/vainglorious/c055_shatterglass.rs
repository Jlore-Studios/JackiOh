//! SPEC §8.16 VG #55 Shatterglass (R5865900). A Field Spell, Item and Crystal-Item. Spell Damage +3 (Radiant
//! +6) is a catalog keyword; it has no Durability. Activate (once a turn, R384): deal `damage` to one
//! declared target, either side, Unit or hero; the hit is Affected by Spell Damage (R5865219), so its
//! controller's Spell Damage, its own included, raises it.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-055";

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
    const FRIEND: &str = "stand-in (1) 9/9";
    /// Starting hero health (§2.1).
    const HERO: i32 = 30;
    const DAMAGE: i32 = 1;
    const SPELL_DAMAGE: i32 = 3;
    const RADIANT_SPELL_DAMAGE: i32 = 6;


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
        fn r5865900_a_friendly_unit_may_be_its_target() {
            let mut s = lit(false, json!([FRIEND]));
            let friend = s.card(FRIEND).clone();
            s.activate(ID, json!({ "targets": pick::instance(&friend) }));
            s.expect_stats(&friend, json!({ "health": 9 - DAMAGE - SPELL_DAMAGE }));
        }

        #[test]
        fn r384_it_activates_once_a_turn_and_stays() {
            let mut s = lit(false, json!([]));
            let card = s.card(ID).clone();
            at_hero(&mut s);
            s.expect_refused(at_hero);
            s.expect_in_zone(&card, "field");
            s.expect_health(P2, HERO - DAMAGE - SPELL_DAMAGE);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865900_its_doubled_spell_damage_raises_its_hit() {
            let mut s = lit(true, json!([]));
            at_hero(&mut s);
            s.expect_health(P2, HERO - DAMAGE - RADIANT_SPELL_DAMAGE);
        }
    }
}
