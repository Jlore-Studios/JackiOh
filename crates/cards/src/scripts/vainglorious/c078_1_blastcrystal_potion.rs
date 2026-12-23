//! SPEC §8.16 VG #78.1 Blastcrystal Potion (R5865100, R703, R59, R8341007, R8846002, R767000).
//! Destroy a needed Unit target, either side (R703), and pay Overload (`overload`) as `next_turn_mana`
//! (R5382004). Radiant's Cleave also destroys those beside it, all before one state check (R59).
//! `script_before_8846` destroyed one of its caster's mana crystals for good instead (R3569008).

use jackioh_engine::play_choices::overload_waived_on;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-078-1";

/// Replays before #8846: the mana crystals it destroyed.
const CRYSTALS_BEFORE_8846: i32 = 1;

/// Needed (R703): with no Unit on the field the play is refused.
fn targets() -> Vec<TargetDecl> {
    let mut decl = TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }));
    decl.required = Some(true);
    vec![decl]
}

fn blastcrystal(radiant: bool, overload: bool) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |ctx| {
            let mut effects = vec![destroy(json_as(json!({ "target": { "of": "chosen" } })))];
            if radiant {
                effects.push(destroy_adjacent_to(json_as(json!({ "target": { "of": "chosen" } }))));
            }
            if !overload {
                effects.push(lose_max_mana(json_as(json!({ "amount": CRYSTALS_BEFORE_8846 }))));
            } else if !ctx.self_.as_ref().is_some_and(overload_waived_on) {
                effects.push(next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "overload") }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: blastcrystal(false, true), radiant: blastcrystal(true, true) }
}

/// R767000: until issue #8846 it destroyed one of its caster's mana crystals and had no Overload.
pub fn script_before_8846() -> CardScripts {
    CardScripts { base: blastcrystal(false, false), radiant: blastcrystal(true, false) }
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_8846};
    use crate::testing::*;

    /// The scenario after the cast, and the caster's max mana before it.
    fn blast(radiant: bool) -> (Scenario, i32) {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "mana": 5 },
            "p2": {
                "hand": [FILLER],
                "field": [{ "def": MENACE, "lane": 1 }, { "def": MENACE, "lane": 2 }, { "def": MENACE, "lane": 3 }],
            },
        }));
        let middle = s.unit_at(P2, 2).id;
        let max = max_mana_of(s.state(), P1);
        s.play(ID, pick::targets(pick::id(&middle)));
        (s, max)
    }

    /// The mana the caster has as their next turn starts, and their max then.
    fn next_turn(s: &mut Scenario) -> (i32, i32) {
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.end_turn().end_turn();
        (s.state().players[P1].mana.current, max_mana_of(s.state(), P1))
    }

    fn overloads_and_keeps_every_crystal(radiant: bool) {
        let (mut s, max) = blast(radiant);
        assert_eq!(max_mana_of(s.state(), P1), max, "no crystal lost");
        let (current, max) = next_turn(&mut s);
        assert_eq!(current, max - 1, "Overload (1): one less next turn");
    }

    #[test]
    fn r8846002_r767000_the_script_kept_for_before_8846_destroys_a_crystal_and_has_no_overload() {
        for radiant in [false, true] {
            crate::under_kept(ID, script_before_8846(), || {
                let (mut s, max) = blast(radiant);
                assert_eq!(max_mana_of(s.state(), P1), max - 1, "one crystal fewer");
                let (current, max) = next_turn(&mut s);
                assert_eq!(current, max, "no Overload");
            });
        }
    }

    fn standing(s: &Scenario) -> usize {
        (1..=3).filter(|lane| s.unit(P2, *lane).is_some()).count()
    }

    mod base {
        use super::*;

        #[test]
        fn destroys_the_unit() {
            let (s, _) = blast(false);
            assert!(s.unit(P2, 2).is_none(), "the target is destroyed");
            assert_eq!(standing(&s), 2, "its neighbours stand");
        }

        #[test]
        fn r8846002_overloads_1_and_keeps_every_crystal() {
            overloads_and_keeps_every_crystal(false);
        }

        #[test]
        fn refused_with_no_unit_on_the_field() {
            let mut s = scenario(json!({
                "p1": { "hand": [ID, FILLER], "mana": 5 },
                "p2": { "hand": [FILLER] },
            }));
            assert!(!s.can_play(ID));
            s.expect_refused(|s| s.play(ID, json!({})));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn cleave_destroys_the_units_beside_it_too() {
            let (s, _) = blast(true);
            assert_eq!(standing(&s), 0, "the target and both neighbours");
        }

        #[test]
        fn r8846002_overloads_1_and_keeps_every_crystal() {
            overloads_and_keeps_every_crystal(true);
        }
    }
}
