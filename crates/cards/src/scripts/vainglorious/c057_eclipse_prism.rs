//! SPEC §8.16 VG #57 Eclipse Prism (R5865900). A Field Spell Crystal-Item; Spell Damage +2 (Radiant +4),
//! Brittle 2, Durability 1. Activate, once a turn (R384): `damage` to a declared Unit or hero, either side,
//! Affected by Spell Damage (R5865219). Each use spends Durability (R5236000; at 0, R5236002).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-057";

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
    const HERO: i32 = 30;
    const DAMAGE: i32 = 1;
    const SPELL_DAMAGE: i32 = 2;
    const RADIANT_SPELL_DAMAGE: i32 = 4;
    const DURABILITY: i32 = 1;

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

    #[test]
    fn r5236002_its_durability_1_is_spent_by_1_uses() {
        for radiant in [false, true] {
            let mut s = lit(radiant, json!([]));
            let card = s.card(ID).clone();
            for left in (0..DURABILITY).rev() {
                at_hero(&mut s);
                if left > 0 {
                    assert_eq!(durability_left(s.state(), s.card(&card.id)), Some(left));
                    run_as(&mut s, refresh_activates(), P1);
                }
            }
            let spell_damage = if radiant { RADIANT_SPELL_DAMAGE } else { SPELL_DAMAGE };
            s.expect_health(P2, HERO - DURABILITY * (DAMAGE + spell_damage));
            s.expect_in_zone(&card, "graveyard");
        }
    }

    #[test]
    fn brittle_2_it_crumbles_at_its_controllers_second_start_of_turn() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "mana": 10, "library": filler(6) },
                "p2": { "hand": [FILLER], "library": filler(6) },
            }));
            let id = s.card(ID).id.clone();
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(active_brittle_count(s.card(&id)), Some(2));
            s.end_turn().end_turn();
            s.expect_in_zone(&id, "field");
            s.end_turn().end_turn();
            s.expect_in_zone(&id, "graveyard");
        }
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
