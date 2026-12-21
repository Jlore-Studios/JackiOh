//! SPEC §8.16 VG #56 Healing Flask (R5865659, R384, R453, R5236000, R81, R767000).
//! Activate once a turn (R384), spending a Durability (R5236000): cast a new Book of Heal, Classic #3 (R453;
//! Radiant: its Radiant face) at the target the Activate declares, Book of Heal's own declaration (R19, R656),
//! so the pick rides the action (R81) and the cast asks no one (`aimAt`, `aimOnly`). Through the version before
//! #8684 the Activate declared none and the cast asked; `script_before_8684` keeps that for those versions'
//! replays (R767000).

use jackioh_engine::effects::cast_new;
use jackioh_engine::prelude::*;

use crate::scripts::classic::c003_book_of_heal;

pub const ID: &str = "vainglorious-056";

const BOOK_OF_HEAL: &str = "classic-003";
const USES: i32 = 1;

fn face(radiant: bool) -> Script {
    let pour = ActivationDecl {
        id: "pour".to_string(),
        label: if radiant { "Cast a Radiant Book of Heal" } else { "Cast Book of Heal" }.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: c003_book_of_heal::targets(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let Some(aim) = ctx.targets.first().map(option_key) else {
                return Vec::new();
            };
            vec![cast_new(json_as(json!({
                "def": BOOK_OF_HEAL,
                "radiant": radiant,
                "aimAt": aim,
                "aimOnly": true,
            })))]
        }),
    };
    Script {
        activations: vec![pour],
        ..Script::default()
    }
}

/// R767000: the Activate before #8684 declared no target and the cast asked its controller for one.
fn face_before_8684(radiant: bool) -> Script {
    let pour = ActivationDecl {
        targets: Vec::new(),
        run: hook(move |_ctx| vec![cast_new(json_as(json!({ "def": BOOK_OF_HEAL, "radiant": radiant })))]),
        ..face(radiant).activations.remove(0)
    };
    Script {
        activations: vec![pour],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

/// R767000, R5865659: the script before #8684 (no declared target; the cast asks).
pub fn script_before_8684() -> CardScripts {
    CardScripts {
        base: face_before_8684(false),
        radiant: face_before_8684(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::scripts::classic::c003_book_of_heal;
    use crate::testing::*;

    const BOOK_OF_HEAL: &str = "classic-003";
    const BODY: &str = "stand-in (1) 4/4";

    fn flask(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [FILLER],
                "backrow": [{ "def": super::ID, "radiant": radiant, "faceUp": true }],
                "field": [BODY],
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        s.state_mut().players.p1.hero.health = 1;
        s
    }

    fn healed(s: &Scenario) -> i32 {
        hero_of(s.state(), P1).health - 1
    }

    fn book_heal(radiant: bool) -> i32 {
        let def = card_def(BOOK_OF_HEAL);
        let param = def.params.as_ref().and_then(|params| params.iter().find(|param| param.key == "heal")).expect("heal");
        if radiant { param.radiant } else { param.base }
    }

    /// The pour, aimed at `p1`'s hero with the activation (R81); the cast asks no one.
    fn pour(s: &mut Scenario) {
        s.activate(super::ID, json!({ "ability": "pour", "targets": pick::hero("p1") }));
        assert!(s.state().pending.is_none(), "the cast opens no prompt");
    }

    /// The targets of every `pour` the seat is offered.
    fn offered_pours(s: &Scenario) -> Vec<Value> {
        s.offered(P1)
            .iter()
            .map(js)
            .filter(|action| action["type"] == "activate" && action["ability"] == "pour")
            .map(|action| action["targets"].clone())
            .collect()
    }

    #[test]
    fn r5865659_the_pour_declares_book_of_heals_target_on_both_faces() {
        crate::register_all();
        let scripts = super::script();
        let book = c003_book_of_heal::script();
        for (face, radiant) in [(&scripts.base, false), (&scripts.radiant, true)] {
            assert_eq!(js(&face.activations[0].targets), js(&book.base.targets), "radiant: {radiant}");
        }
        for radiant in [false, true] {
            let s = flask(radiant);
            let pours = offered_pours(&s);
            let own_unit = pick::unit_at(&s, P1, 1);
            assert_eq!(pours.len(), 3, "the own unit and both heroes: {pours:?}");
            for target in [own_unit[0].clone(), pick::hero("p1")[0].clone(), pick::hero("p2")[0].clone()] {
                assert!(pours.contains(&json!([target])), "{target} is offered: {pours:?}");
            }
        }
    }

    #[test]
    fn r5865659_r5236000_two_uses_spend_its_durability() {
        for radiant in [false, true] {
            let mut s = flask(radiant);
            pour(&mut s);
            s.end_turn();
            s.end_turn();
            pour(&mut s);
            s.expect_in_zone(super::ID, "graveyard");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5865659_r453_casts_a_book_of_heal_at_the_target_its_controller_picks() {
            let mut s = flask(false);
            pour(&mut s);
            assert_eq!(healed(&s), book_heal(false));
            s.expect_refused(|s| s.activate(super::super::ID, json!({ "ability": "pour", "targets": pick::hero("p1") })));
        }

        #[test]
        fn r5865659_a_unit_target_is_healed_and_an_activation_without_one_is_refused() {
            let mut s = flask(false);
            s.state_mut().players.p1.hero.health = 5;
            let unit = s.unit_at(P1, 1).id.clone();
            s.card_mut(&unit).damage = 3;
            s.expect_refused(|s| s.activate(super::super::ID, json!({ "ability": "pour" })));
            s.activate(super::super::ID, json!({ "ability": "pour", "targets": pick::unit_at(&s, P1, 1) }));
            assert!(s.state().pending.is_none(), "the cast opens no prompt");
            assert_eq!(s.unit_at(P1, 1).damage, (3 - book_heal(false)).max(0));
            assert_eq!(hero_of(s.state(), P1).health, 5, "only the aimed unit is healed");
        }

        #[test]
        fn r5865659_the_script_kept_for_before_8684_declares_no_target_and_the_cast_asks() {
            assert!(super::super::script_before_8684().base.activations[0].targets.is_empty());
            assert!(super::super::script_before_8684().radiant.activations[0].targets.is_empty());
            crate::under_kept(super::super::ID, super::super::script_before_8684(), || {
                let mut s = flask(false);
                s.activate(super::super::ID, json!({ "ability": "pour" }));
                s.answer(json!("hero:p1"));
                assert_eq!(healed(&s), book_heal(false));
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865659_casts_a_radiant_book_of_heal() {
            let mut s = flask(true);
            pour(&mut s);
            assert_eq!(healed(&s), book_heal(true));
        }
    }
}
