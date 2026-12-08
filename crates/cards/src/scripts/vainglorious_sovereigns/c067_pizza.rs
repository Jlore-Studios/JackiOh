//! SPEC §8.16 VS #67 Pizza (R6063100, R58, §2.4, §6.3).
//! Cast on draw (`StaticFlags.cast_on_draw`, R58): it casts itself as it is drawn and its player draws
//! again; the cast heals its caster's hero `heal` (§6.3: a hero's heal has no cap). Both faces' scripts are
//! one, the Radiant face's 8 its declared `heal`.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-067";

fn pizza() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            cast_on_draw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(|ctx| {
            vec![heal(json_as(json!({
                "target": { "of": "selfHero" },
                "amount": param(&*ctx, "heal"),
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: pizza(),
        radiant: pizza(),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{def_ids, scenario};

    const STOCKPILE: &str = "core-005"; // Stockpile
    const VOID: &str = "core-100";

    /// p1 draws it at the start of its next turn, at `health`.
    fn drawn(radiant: bool, health: i32) -> Scenario {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": {
                "health": health,
                "library": [{ "def": ID, "radiant": radiant }, VOID, VOID, VOID],
            },
            "p2": { "hand": [STOCKPILE], "library": crate::filler(4) },
        }));
        s.end_turn();
        s
    }

    mod base {
        use super::*;

        #[test]
        fn r58_drawn_it_heals_your_hero_4_and_the_draw_repeats() {
            let mut s = drawn(false, 20);
            s.expect_health(P1, 24);
            assert_eq!(def_ids(&s.state().players.p1.hand), vec![VOID.to_string()]);
            assert!(def_ids(&s.state().players.p1.graveyard).contains(&ID.to_string()));
        }

        #[test]
        fn r58_the_heal_takes_your_hero_past_its_starting_health() {
            let mut s = drawn(false, HERO_HEALTH - 1);
            s.expect_health(P1, HERO_HEALTH + 3);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r58_drawn_it_heals_your_hero_8() {
            let mut s = drawn(true, 20);
            s.expect_health(P1, 28);
        }
    }
}
