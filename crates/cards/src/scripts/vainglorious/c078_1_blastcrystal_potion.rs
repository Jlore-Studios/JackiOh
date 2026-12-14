//! SPEC §8.16 VG #78.1 Blastcrystal Potion (R5865100, R703, R59, R3569008).
//! A needed Unit target, either side (R703): `destroy` it and `lose_max_mana` 1 of its caster's (S+ #82's
//! lasting loss, VG2). The Radiant face's Cleave also `destroy_adjacent_to` it, all before one state check
//! (R59).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-078-1";

/// The mana crystals it destroys.
const CRYSTALS: i32 = 1;

/// Needed (R703): with no Unit on the field the play is refused.
fn targets() -> Vec<TargetDecl> {
    let mut decl = TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }));
    decl.required = Some(true);
    vec![decl]
}

fn blastcrystal(radiant: bool) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |_ctx| {
            let mut effects = vec![destroy(json_as(json!({ "target": { "of": "chosen" } })))];
            if radiant {
                effects.push(destroy_adjacent_to(json_as(json!({ "target": { "of": "chosen" } }))));
            }
            effects.push(lose_max_mana(json_as(json!({ "amount": CRYSTALS }))));
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: blastcrystal(false), radiant: blastcrystal(true) }
}

#[cfg(test)]
mod tests {
    use super::ID;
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

    fn standing(s: &Scenario) -> usize {
        (1..=3).filter(|lane| s.unit(P2, *lane).is_some()).count()
    }

    mod base {
        use super::*;

        #[test]
        fn destroys_the_unit_and_one_of_your_mana_crystals() {
            let (s, max) = blast(false);
            assert!(s.unit(P2, 2).is_none(), "the target is destroyed");
            assert_eq!(standing(&s), 2, "its neighbours stand");
            assert_eq!(max_mana_of(s.state(), P1), max - 1, "one crystal fewer");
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
            let (s, max) = blast(true);
            assert_eq!(standing(&s), 0, "the target and both neighbours");
            assert_eq!(max_mana_of(s.state(), P1), max - 1, "one crystal fewer");
        }
    }
}
