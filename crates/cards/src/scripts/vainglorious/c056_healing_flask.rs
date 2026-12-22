//! SPEC §8.16 VG #56 Healing Flask (R5865659, R8684000, R384, R453, R5236000, R81, R703, R767000).
//! Activate once a turn (R384), spending a Durability (R5236000): cast a new Book of Heal, Classic #3 (R453;
//! Radiant: its Radiant face) at the target the Activate declares. That is Book of Heal's own declaration
//! (R19, R656) less what the Book, a Spell, could not aim at (R450, R4353002), so the pick rides the action
//! (R81) and the cast asks no one (`aimAt`, `aimOnly`), its targeting cost paid by the Activate (`aimPaid`,
//! R8684000). The pick is needed (R703): with nothing to aim at, the Activate is not offered and nothing is
//! spent. Through the version before #8684 the Activate declared none and the cast asked;
//! `script_before_8684` keeps that for those versions' replays (R767000).

use jackioh_engine::effects::cast_new;
use jackioh_engine::legal_selections_for;
use jackioh_engine::prelude::*;

use crate::scripts::classic::c003_book_of_heal;

pub const ID: &str = "vainglorious-056";

const BOOK_OF_HEAL: &str = "classic-003";
const USES: i32 = 1;

/// The target Checks rule.
const BOOK_CAN_AIM: &str = "bookOfHealCanAim";

/// R5865659: Book of Heal's declaration, narrowed to what the Book it casts can aim at, and needed (R703).
fn targets() -> Vec<TargetDecl> {
    let mut targets = c003_book_of_heal::targets();
    for decl in &mut targets {
        decl.required = Some(true);
        if let Some(filter) = decl.filter.as_mut() {
            filter.check = Some(BOOK_CAN_AIM.to_string());
        }
    }
    targets
}

/// Whether a new Book of Heal could pick this now. The Flask is no Spell, so its own pick would offer a unit
/// or hero Immune to Spells, or an Evasive unit, that the cast then could not aim at.
fn book_can_aim(args: TargetCheckArgs<'_>) -> bool {
    // A scratch counter: the probe is read and dropped, never in the game.
    let mut book = new_instance(&mut 0_u32, BOOK_OF_HEAL, args.player, Zone::Resolving { player: args.player });
    book.radiant = args.radiant;
    c003_book_of_heal::targets()
        .iter()
        .any(|decl| legal_selections_for(args.state, args.player, &book, decl).contains(args.selection))
}

fn face(radiant: bool) -> Script {
    let pour = ActivationDecl {
        id: "pour".to_string(),
        label: if radiant { "Cast a Radiant Book of Heal" } else { "Cast Book of Heal" }.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: targets(),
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
                "aimPaid": true,
            })))]
        }),
    };
    Script {
        activations: vec![pour],
        target_checks: IndexMap::from([(BOOK_CAN_AIM, target_check(book_can_aim))]),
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
    const AEGIS: &str = "vainglorious-008";
    const GHOST: &str = "classic-089";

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
            let mut declared = js(&face.activations[0].targets);
            let check = declared[0]["filter"].as_object_mut().and_then(|filter| filter.remove("check"));
            assert_eq!(check, Some(json!("bookOfHealCanAim")), "radiant: {radiant}");
            let required = declared[0].as_object_mut().and_then(|decl| decl.remove("required"));
            assert_eq!(required, Some(json!(true)), "radiant: {radiant}");
            assert_eq!(declared, js(&book.base.targets), "radiant: {radiant}");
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

    /// Aegis (VG #8) makes `p1`'s hero and its Units Immune to Spells: the Book could aim at neither, so the
    /// pour offers neither.
    #[test]
    fn r5865659_an_immune_to_spells_unit_or_hero_is_not_offered() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [FILLER],
                    "backrow": [{ "def": super::ID, "radiant": radiant, "faceUp": true }, { "def": AEGIS, "faceUp": true }],
                    "field": [BODY],
                    "library": filler(6),
                },
                "p2": { "hand": [FILLER], "field": [BODY], "library": filler(6) },
            }));
            let pours = offered_pours(&s);
            assert_eq!(pours.len(), 2, "the enemy's unit and hero: {pours:?}");
            for target in [pick::unit_at(&s, P2, 1)[0].clone(), pick::hero("p2")[0].clone()] {
                assert!(pours.contains(&json!([target])), "{target} is offered: {pours:?}");
            }
            s.expect_refused(|s| s.activate(super::ID, json!({ "ability": "pour", "targets": pick::hero("p1") })));
            let own = pick::unit_at(&s, P1, 1);
            s.expect_refused(|s| s.activate(super::ID, json!({ "ability": "pour", "targets": own })));
        }
    }

    /// Aegis on both sides leaves the Book nothing to aim at, so the needed pick (R703) bars the pour: it is
    /// not offered, a bare one is refused, and no use or Durability goes on a cast of nothing.
    #[test]
    fn r5865659_with_nothing_the_book_could_aim_at_the_pour_is_not_offered() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [FILLER],
                    "backrow": [{ "def": super::ID, "radiant": radiant, "faceUp": true }, { "def": AEGIS, "faceUp": true }],
                    "library": filler(6),
                },
                "p2": { "hand": [FILLER], "backrow": [{ "def": AEGIS, "faceUp": true }], "library": filler(6) },
            }));
            let pours = offered_pours(&s);
            assert!(pours.is_empty(), "radiant {radiant}: {pours:?}");
            s.expect_refused(|s| s.activate(super::ID, json!({ "ability": "pour" })));
            s.expect_refused(|s| s.activate(super::ID, json!({ "ability": "pour", "targets": [] })));
        }
    }

    /// An Evasive Unit is no Spell's `target` (R4353002), so not the pour's either, even with the Flask
    /// standing as a Unit (Animated, with stats), whose own picks Evasive does not bar.
    #[test]
    fn r5865659_an_evasive_unit_is_not_offered_to_a_flask_standing_as_a_unit() {
        let mut s = flask(false);
        let body = s.unit_at(P1, 1).id.clone();
        s.card_mut(&body).granted_keywords.push(json_as(json!({ "kind": "Evasive" })));
        let item = s.card_mut(super::ID);
        item.stats_override = Some(json_as(json!({ "attack": 1, "health": 1 })));
        item.granted_keywords.push(json_as(json!({ "kind": "Animated on your turn" })));
        s.end_turn();
        s.end_turn();
        let standing = pick::unit_at(&s, P1, 2);
        assert_eq!(s.unit_at(P1, 2).def_id, super::ID, "setup: the Flask stands as a Unit");
        let pours = offered_pours(&s);
        assert_eq!(pours.len(), 3, "the Flask itself and both heroes, not the Evasive unit: {pours:?}");
        assert!(pours.contains(&json!([standing[0]])), "the Flask is offered: {pours:?}");
    }

    /// Paul Allen's Ghost (C #89) costs two discards to target: the Activate pays them, and the cast it makes
    /// does not ask the hand to afford it again, so a hand of exactly two still heals it.
    #[test]
    fn r8684000_the_cast_heals_a_target_whose_cost_the_activate_paid() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [FILLER, FILLER],
                    "backrow": [{ "def": super::ID, "radiant": radiant, "faceUp": true }],
                    "library": filler(6),
                },
                "p2": { "hand": [FILLER], "field": [{ "def": GHOST, "damage": 4 }], "library": filler(6) },
            }));
            let ghost = pick::unit_at(&s, P2, 1);
            s.activate(super::ID, json!({ "ability": "pour", "targets": ghost }));
            assert!(s.state().pending.is_none(), "the cast opens no prompt");
            assert!(s.hand(P1).is_empty(), "radiant {radiant}: the two discards are paid once");
            assert_eq!(s.unit_at(P2, 1).damage, (4 - book_heal(radiant)).max(0), "radiant {radiant}");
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
