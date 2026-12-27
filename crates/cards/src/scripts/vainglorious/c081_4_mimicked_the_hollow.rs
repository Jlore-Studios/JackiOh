//! SPEC §8.16 VG #81.4 Mimicked The Hollow (R5865100, R1, R757, R384, R5865309, R5865962, R5865969).
//! Also R767000 and R9131000 (Immutable by its script, not its text).
//! A Field Spell token of #81. Cry: its hero Immune until its controller's next turn begins. Activate, once a
//! turn: `cast_last_played`, a copy of the last Spell or Unit its controller played, at its printed cost less 2
//! (Radiant: free), on that play's face; offered only while there is one and its price can be paid.
//! Since #8566 its Cry also gives your hero `armor` Armor (3, Radiant 6; `with_hero_armor`, R8566003).
//! R9023000: the play it would copy, on the face it was played with.

use jackioh_engine::credit::can_pay;
use jackioh_engine::effects::{CastLastPlayedArgs, cast_last_played, last_played_copy_price};
use jackioh_engine::prelude::*;

use super::c081_the_mimicked_otherworld::with_hero_armor;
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
        static_flags: Some(StaticFlags {
            indestructible_is_immutable: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(|_ctx| vec![make_hero_immune(MakeHeroImmuneArgs::default())])),
        activations: vec![echo(free)],
        preview: Some(preview()),
        ..Script::default()
    }
}

fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        let last = last_spell_or_unit_played(ctx.state, ctx.controller);
        let named = last.as_ref().map(|last| (last.def_id.as_str(), last.radiant));
        vec![card_preview(ctx.state, "the last Spell or Unit you played", named)]
    })
}

pub fn script() -> CardScripts {
    CardScripts {
        base: with_hero_armor(hollow(false)),
        radiant: with_hero_armor(hollow(true)),
    }
}

/// R767000, R8566003: through #8566 its Cry gave no Armor.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: hollow(false),
        radiant: hollow(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const THREE: &str = "stand-in (3) 3/3";

    fn board(radiant: bool, seed: &str, mana: i32) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [THREE, { "def": ID, "radiant": radiant }, FILLER], "library": crate::filler(4), "mana": mana },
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
        // Its controller's next turn begins: the immunity is over by the opponent's next attack.
        s.end_turn();
        s.end_turn();
        let then = s.state().players.p1.hero.health;
        s.attack(attacker.as_str(), "hero");
        let armor = if radiant { 6 } else { 3 };
        assert_eq!(s.state().players.p1.hero.health, then - (6 - armor), "radiant {radiant}: no longer immune");
    }

    #[test]
    fn r9131000_either_face_is_indestructible_and_so_immutable() {
        for radiant in [false, true] {
            let mut s = board(radiant, "vg-081-4-keywords", 10);
            s.play(ID, json!({}));
            let keywords = jackioh_engine::layers::keywords_of(s.state(), s.card(ID));
            assert!(has_keyword(&keywords, KeywordKind::Indestructible));
            assert!(!has_keyword(&keywords, KeywordKind::Immutable), "R9131000: not printed");
            assert!(jackioh_engine::layers::is_immutable(s.state(), s.card(ID)));
        }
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
        fn r5865962_when_its_controller_cannot_pay_the_copy_the_activate_is_not_offered() {
            // (3) and (3) spend all 6: the copy's (1) cannot be paid.
            let mut s = board(false, "vg-081-4-broke", 6);
            s.play(THREE, json!({}));
            s.play(ID, json!({}));
            assert_eq!(mana(&s), 0);
            let card = s.card(ID);
            assert!(s.activations_of(card.id.as_str()).is_empty());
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
        fn r5865962_with_no_mana_left_the_free_copy_is_still_offered() {
            let mut s = board(true, "vg-081-4-rbroke", 6);
            s.play(THREE, json!({}));
            s.play(ID, json!({}));
            assert_eq!(mana(&s), 0);
            let card = s.card(ID);
            assert!(!s.activations_of(card.id.as_str()).is_empty());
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

    #[test]
    fn r8566003_its_cry_gives_your_hero_3_armor_radiant_6() {
        use crate::scripts::vainglorious::c081_the_mimicked_otherworld::armor_from_cry;
        assert_eq!(armor_from_cry(super::ID, false, None), 3);
        assert_eq!(armor_from_cry(super::ID, true, None), 6);
        assert_eq!(armor_from_cry(super::ID, false, Some(super::script_before_balance_vg_ii())), 0);
    }

    #[test]
    fn r9023000_it_names_the_play_its_activate_then_copies() {
        let label = "the last Spell or Unit you played";
        for radiant in [false, true] {
            let mut s = board(radiant, "vg-081-4-brace", 10);
            assert_eq!(braced_in_hand(&s, P1, ID), format!("{label} {{—}}"));
            s.play(THREE, json!({}));
            let named = format!("{label} {{{}}}", def_of(Some(s.state()), THREE).name);
            assert_eq!(braced_in_hand(&s, P1, ID), named);
            s.play(ID, json!({}));
            for viewer in [P1, P2] {
                assert_eq!(braced(&s, viewer, ID), named, "a Field Spell is neither");
            }
            s.activate(ID, json!({}));
            assert_eq!(threes(&s), 2, "radiant {radiant}");
        }
    }
}
