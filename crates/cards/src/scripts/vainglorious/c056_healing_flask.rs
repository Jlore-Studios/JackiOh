//! SPEC §8.16 VG #56 Healing Flask (R5865659, R384, R453, R5236000).
//! "Book of Heal" is Classic #3 (`refs`). Activate once a turn (R384): a Cast of a new Book of Heal (R453,
//! `cast_new`; Radiant: its Radiant face) for the Flask's controller, who picks its target as the cast asks.
//! Each use spends one Durability (R5236000); at 0 the Flask goes to the graveyard.

use jackioh_engine::effects::cast_new;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-056";

/// C #3 Book of Heal.
const BOOK_OF_HEAL: &str = "classic-003";
const USES: i32 = 1;

fn face(radiant: bool) -> Script {
    let pour = ActivationDecl {
        id: "pour".to_string(),
        label: if radiant { "Cast a Radiant Book of Heal" } else { "Cast Book of Heal" }.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| vec![cast_new(json_as(json!({ "def": BOOK_OF_HEAL, "radiant": radiant })))]),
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

#[cfg(test)]
mod tests {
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

    fn pour(s: &mut Scenario) {
        s.activate(super::ID, json!({ "ability": "pour" }));
        s.answer(json!("hero:p1"));
    }

    mod base {
        use super::*;

        #[test]
        fn r5865659_r453_casts_a_book_of_heal_at_the_target_its_controller_picks() {
            let mut s = flask(false);
            pour(&mut s);
            assert_eq!(healed(&s), book_heal(false));
            s.expect_refused(|s| s.activate(super::super::ID, json!({ "ability": "pour" })));
        }

        #[test]
        fn r5865659_r5236000_two_uses_spend_its_durability() {
            let mut s = flask(false);
            pour(&mut s);
            s.end_turn();
            s.end_turn();
            pour(&mut s);
            s.expect_in_zone(super::super::ID, "graveyard");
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
