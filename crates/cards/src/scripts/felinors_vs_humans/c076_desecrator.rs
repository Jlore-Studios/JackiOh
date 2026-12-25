//! SPEC §8.14 FvH #76 Desecrator (R783010, R1, R135, R386).
//! Crater is catalog data (R783010). Cry (R1): the cards in its controller's graveyard counted as the Cry
//! runs and all exiled (`exile_matching` over it, Classic #50's shape; R135), then a permanent `buff` of
//! +stats/+stats for each on itself (R386). A summoned Desecrator runs no Cry.

use jackioh_engine::prelude::*;

use crate::live_counts::in_hand;

pub const ID: &str = "felinorsvshumans-076";

fn desecrator() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let exiled = zone_count(ctx.state, ctx.controller, OffFieldZone::Graveyard);
            let mut effects =
                vec![exile_matching(json_as(json!({ "zones": ["graveyard"], "player": "self" })))];
            if exiled > 0 {
                let gain = exiled * param(&*ctx, "stats");
                effects.push(buff(json_as(json!({
                    "target": { "of": "self" },
                    "attack": gain,
                    "health": gain,
                }))));
            }
            effects
        })),
        preview: Some(in_hand(|ctx| {
            let buried = zone_count(ctx.state, ctx.controller, OffFieldZone::Graveyard);
            [count_preview("for each card exiled", buried)]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script on both faces: the number and stats are catalog data.
    let base = desecrator();
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

// FvH #76 Desecrator — SPEC §8.14 row 76 (R1, R135, R386, R783010).
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const DEAD: &str = "stand-in (1) Spell";

    const STATS: i32 = 1;
    const RADIANT_STATS: i32 = 2;

    fn desecrated(radiant: bool, mine: usize) -> Scenario {
        let mut s = weapon_board(
            "fvh076",
            json!({
                "hand": [card_spec(ID, radiant)],
                "graveyard": vec![DEAD; mine],
                "library": filler(4),
            }),
            json!({ "graveyard": [DEAD, DEAD] }),
        );
        s.play(ID, json!({}));
        s
    }

    fn grows(radiant: bool, printed: i32, per_card: i32) {
        let mut s = desecrated(radiant, 3);
        assert!(s.pile(P1, "graveyard").is_empty());
        assert_eq!(s.pile(P1, "exile").len(), 3);
        assert_eq!(s.pile(P2, "graveyard").len(), 2, "only your own graveyard");
        let grown = printed + 3 * per_card;
        s.expect_stats(ID, json!({ "attack": grown, "health": grown }));
    }

    fn crater_reaches_play(radiant: bool) {
        let s = desecrated(radiant, 0);
        assert!(unit_has(s.state(), &s.unit_at(P1, 1), KeywordKind::Crater));
    }

    mod base {
        use super::*;

        #[test]
        fn exiles_your_graveyard_and_gains_1_1_for_each_card_exiled() {
            grows(false, STATS, STATS);
        }

        #[test]
        fn an_empty_graveyard_gains_nothing() {
            let mut s = desecrated(false, 0);
            s.expect_stats(ID, json!({ "attack": STATS, "health": STATS }));
        }

        #[test]
        fn its_crater_reaches_play() {
            crater_reaches_play(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn exiles_your_graveyard_and_gains_2_2_for_each_card_exiled() {
            grows(true, RADIANT_STATS, RADIANT_STATS);
        }

        #[test]
        fn its_crater_reaches_play() {
            crater_reaches_play(true);
        }
    }
}
