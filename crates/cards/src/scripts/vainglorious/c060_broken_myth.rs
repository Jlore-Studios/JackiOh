//! SPEC §8.16 VG #60 Broken Myth (R5865903). A Field Spell, Item and Crystal-Item; Spell Damage +1 (Radiant
//! +2) and Durability 2 are catalog keywords. Activate (once a turn, R384, spending Durability, R5236000,
//! R5236002): Destroy one declared permanent, either side, a Unit or a face-up backrow card, whose cost now
//! (R396) is at most `LIMIT`, (1) Improved by Spell Damage (R5865308, its own included). A face-down card
//! shows no cost, so it is no target. The faces differ only in their Spell Damage.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-060";

const USES: i32 = 1;
/// The printed cost limit, (1), before Spell Damage improves it.
const LIMIT: i32 = 1;
const CHEAP_ENOUGH: &str = "cheapEnough";

fn cheap_enough() -> TargetCheck {
    target_check(|args| {
        let Some(candidate) = args.candidate else {
            return false;
        };
        let hidden = face_down_cards(args.state, candidate.controller)
            .iter()
            .any(|card| card.id == candidate.id);
        !hidden && cost_now(args.state, candidate) <= improved_by_spell_damage(args.state, args.player, LIMIT)
    })
}

fn face() -> Script {
    let shatter = ActivationDecl {
        id: "shatter".to_string(),
        label: "Destroy a cheap permanent".to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "any", "of": ["unit", "backrow"], "check": CHEAP_ENOUGH }),
        )],
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(|_ctx| vec![destroy(json_as(json!({ "target": { "of": "chosen" } })))]),
    };
    Script {
        activations: vec![shatter],
        target_checks: IndexMap::from([(CHEAP_ENOUGH, cheap_enough())]),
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
    const TWO: &str = "stand-in (2) 3/3";
    const THREE: &str = "stand-in (3) 9/9";
    const FIELD_SPELL: &str = "stand-in (2) Field Spell";
    const TRAP: &str = "stand-in (0) Trap";
    const DURABILITY: i32 = 2;

    fn lit(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [SPELL],
                "field": [TWO],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(6),
            },
            "p2": {
                "hand": [SPELL],
                "field": [THREE, TWO],
                "backrow": [{ "def": FIELD_SPELL, "faceUp": true }, { "def": TRAP, "faceUp": false }],
                "library": filler(6),
            },
        }))
    }

    fn enemy(s: &Scenario, def: &str) -> CardInstance {
        let units = s.state().players[P2].units.iter().flatten().filter_map(|pile| pile.last().cloned());
        let backrow = s.state().players[P2].backrow.iter().flatten().cloned();
        units.chain(backrow).find(|card| card.def_id == def).expect("on the enemy side")
    }

    fn shatter(s: &mut Scenario, card: &CardInstance) {
        s.activate(ID, json!({ "targets": pick::instance(card) }));
    }

    mod base {
        use super::*;

        #[test]
        fn r5865903_its_limit_is_improved_by_its_own_spell_damage() {
            let mut s = lit(false);
            let two = enemy(&s, TWO);
            shatter(&mut s, &two);
            s.expect_in_zone(&two, "graveyard");
        }

        #[test]
        fn r5865903_a_dearer_permanent_is_no_target() {
            let mut s = lit(false);
            let three = enemy(&s, THREE);
            s.expect_refused(|s| s.activate(ID, json!({ "targets": pick::instance(&three) })));
        }

        #[test]
        fn r5865903_a_face_up_backrow_card_is_a_target_and_a_face_down_one_is_not() {
            let mut s = lit(false);
            let trap = enemy(&s, TRAP);
            s.expect_refused(|s| s.activate(ID, json!({ "targets": pick::instance(&trap) })));
            let field_spell = enemy(&s, FIELD_SPELL);
            shatter(&mut s, &field_spell);
            s.expect_in_zone(&field_spell, "graveyard");
        }

        #[test]
        fn r5236002_two_uses_spend_its_durability_2() {
            let mut s = lit(false);
            let myth = s.card(ID).clone();
            let two = enemy(&s, TWO);
            shatter(&mut s, &two);
            assert_eq!(durability_left(s.state(), s.card(&myth.id)), Some(DURABILITY - 1));
            run_as(&mut s, refresh_activates(), P1);
            let field_spell = enemy(&s, FIELD_SPELL);
            shatter(&mut s, &field_spell);
            s.expect_in_zone(&myth, "graveyard");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865903_its_spell_damage_2_reaches_a_3_cost() {
            let mut s = lit(true);
            let three = enemy(&s, THREE);
            shatter(&mut s, &three);
            s.expect_in_zone(&three, "graveyard");
        }
    }
}
