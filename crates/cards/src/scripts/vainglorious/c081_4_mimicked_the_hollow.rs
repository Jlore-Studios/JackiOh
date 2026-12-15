//! SPEC §8.16 VG #81.4 Mimicked The Hollow (R5865100, R1, R757, R384, R5865309, R5865962, R5865969).
//! A Field Spell token of #81; Indestructible and Immutable are catalog data. Cry (R1, run as the Field Spell
//! is played): `make_hero_immune`, R757's expiry, through the opponent's next turn, so until its controller's
//! next turn begins. Activate (R384, once a turn): `cast_last_played` (R5865309): its controller pays a copy of
//! the last Spell or Unit they played, at its printed cost less the declared `discount` (2), never below 0
//! (Radiant: for nothing), and casts it on that play's face; a Vainglorious card keeps the log it reads
//! (R5865969). The Activate is offered only while there is such
//! a play and its price can be paid (R5865962), so it never spends a use for nothing.

use jackioh_engine::credit::can_pay;
use jackioh_engine::effects::{CastLastPlayedArgs, cast_last_played, last_played_copy_price};
use jackioh_engine::prelude::*;
use jackioh_engine::recursion_log::last_spell_or_unit_played;

pub const ID: &str = "vainglorious-081-4";

const ABILITY: &str = "echo";

/// The printed discount, should the catalog declare none.
const PRINTED_DISCOUNT: i32 = 2;

/// R5865962: a play to copy, and its price payable (the declared `discount`, R386, else none).
fn can_echo(free: bool) -> ConditionHook {
    condition_hook(move |c| {
        if last_spell_or_unit_played(c.state, c.controller).is_none() {
            return false;
        }
        let discount = if free {
            0
        } else {
            declared_or(c.state, c.self_, "discount", PRINTED_DISCOUNT)
        };
        let price = if free {
            0
        } else {
            last_played_copy_price(c.state, c.controller, discount).unwrap_or(0)
        };
        can_pay(c.state, c.controller, price)
    })
}

fn echo(free: bool) -> ActivationDecl {
    ActivationDecl {
        id: ABILITY.to_string(),
        label: "Play a copy of the last Spell or Unit you played".to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![],
        modes: vec![],
        can_activate: Some(can_echo(free)),
        has: None,
        run: hook(move |ctx| {
            let args = if free {
                CastLastPlayedArgs {
                    free: Some(true),
                    ..Default::default()
                }
            } else {
                CastLastPlayedArgs {
                    discount: Some(param(&*ctx, "discount")),
                    ..Default::default()
                }
            };
            vec![cast_last_played(args)]
        }),
    }
}

fn hollow(free: bool) -> Script {
    Script {
        cry: Some(hook(|_ctx| vec![make_hero_immune(MakeHeroImmuneArgs::default())])),
        activations: vec![echo(free)],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: hollow(false),
        radiant: hollow(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    /// A (3) 3/3 Unit with no text.
    const THREE: &str = "stand-in (3) 3/3";

    fn board(radiant: bool, seed: &str, mana: i32) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [THREE, { "def": ID, "radiant": radiant }, FILLER], "mana": mana },
            "p2": { "hand": [FILLER], "field": ["stand-in (1) 6/6"] },
        }))
    }

    fn threes(s: &Scenario) -> usize {
        active_units_of(s.state(), P1)
            .iter()
            .filter(|card| card.def_id == THREE)
            .count()
    }

    fn cry_makes_the_hero_immune(radiant: bool) {
        let mut s = board(radiant, "vg-081-4-cry", 10);
        s.play(ID, json!({}));
        let before = s.state().players.p1.hero.health;
        s.end_turn();
        let attacker = s.unit_at(P2, 1).id;
        s.attack(attacker.as_str(), "hero");
        assert_eq!(s.state().players.p1.hero.health, before, "radiant {radiant}: immune");
    }

    fn mana(s: &Scenario) -> i32 {
        s.state().players.p1.mana.current
    }

    mod base {
        use super::*;

        #[test]
        fn its_cry_makes_your_hero_immune_until_your_next_turn() {
            cry_makes_the_hero_immune(false);
        }

        #[test]
        fn r5865969_a_game_with_a_vainglorious_card_logs_the_play_the_hollow_copies() {
            let mut s = board(false, "vg-081-4-copy", 10);
            s.play(THREE, json!({}));
            assert!(last_spell_or_unit_played(s.state(), P1).is_some());
            s.play(ID, json!({}));
            let before = mana(&s);
            s.activate(ID, json!({}));
            assert_eq!(threes(&s), 2);
            assert_eq!(before - mana(&s), 1, "(3) less 2");
        }

        #[test]
        fn r5865962_with_nothing_played_the_activate_is_not_offered() {
            let mut s = board(false, "vg-081-4-none", 10);
            s.play(ID, json!({}));
            let card = s.card(ID);
            assert!(s.activations_of(card.id.as_str()).is_empty());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_cry_makes_your_hero_immune_until_your_next_turn() {
            cry_makes_the_hero_immune(true);
        }

        #[test]
        fn its_activate_casts_the_copy_for_free() {
            let mut s = board(true, "vg-081-4-free", 10);
            s.play(THREE, json!({}));
            s.play(ID, json!({}));
            let before = mana(&s);
            s.activate(ID, json!({}));
            assert_eq!(threes(&s), 2);
            assert_eq!(mana(&s), before);
        }
    }
}
