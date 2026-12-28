//! SPEC §8.16 VG #4.3 Mid Mobile Loser (R5865100, R7780001, R1440, R987, R2652001, R9663160).
//! A luck-based coin, shown first (R2652001): heads #98 ICE, tails #99 Glory, on its face (R7780001). The Radiant
//! face prints Lucky 1, so it flips twice and keeps a heads (R9663160).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-004-3";

const ICE: &str = "vainglorious-098";
const GLORY: &str = "vainglorious-099";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let lucky = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me)) + luck_of(&*ctx.state, ctx.controller);
            let coin = flip_coin(ctx, lucky);
            let gained = if coin.heads() { ICE } else { GLORY };
            vec![
                report_rolls(RollKind::Coin, ROLL_COIN_SIDES, vec![coin]),
                add_to_hand(json_as(json!({ "defId": gained, "radiant": radiant }))),
            ]
        })),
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
    use super::*;
    use crate::testing::*;

    const DECK: [&str; 4] = [FILLER, FILLER, FILLER, FILLER];

    fn seated(radiant_face: bool, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant_face }, FILLER], "library": DECK },
            "p2": { "hand": [FILLER], "library": DECK },
        }))
    }

    fn landing(heads: bool, radiant_face: bool) -> Scenario {
        let seed = seed_where("mid-mobile-loser", |seed| {
            let s = seated(radiant_face, seed);
            let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
            // R9663160: Radiant's Lucky 1 flips once more, either heads winning.
            let flips = [rng.coin(), radiant_face && rng.coin()];
            flips.contains(&true) == heads
        });
        seated(radiant_face, &seed)
    }

    fn gained(s: &Scenario) -> Vec<(String, bool)> {
        s.hand(P1)
            .into_iter()
            .filter(|card| card.def_id == ICE || card.def_id == GLORY)
            .map(|card| (card.def_id, card.radiant))
            .collect()
    }

    #[test]
    fn r7780001_heads_adds_ice_and_tails_glory_on_each_face() {
        for radiant_face in [false, true] {
            for (heads, card) in [(true, ICE), (false, GLORY)] {
                let mut s = landing(heads, radiant_face);
                s.play(ID, json!({ "zone": 1 }));
                assert_eq!(gained(&s), vec![(card.to_string(), radiant_face)], "heads {heads}");
            }
        }
    }

    /// R9663160: Radiant's Lucky 1 is two flips, a heads on either giving Radiant ICE; the base face flips once.
    #[test]
    fn r9663160_the_radiant_face_flips_twice_and_keeps_a_heads() {
        let seed = seed_where("mid-mobile-loser-lucky", |seed| {
            let s = seated(true, seed);
            let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
            !rng.coin() && rng.coin()
        });
        for (radiant_face, card, flips) in [(false, GLORY, 1), (true, ICE, 2)] {
            let mut s = seated(radiant_face, &seed);
            let cursor = s.state().rng_cursor;
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(gained(&s), vec![(card.to_string(), radiant_face)]);
            assert_eq!(s.state().rng_cursor - cursor, flips);
        }
        crate::register_all();
        assert_eq!(crate::card_def(ID).radiant.keywords, [Keyword::Lucky { n: 1 }]);
        assert!(crate::card_def(ID).base.keywords.is_empty());
    }

    #[test]
    fn r2652001_the_coin_is_shown_before_the_card_joins_the_hand() {
        let mut s = landing(true, false);
        s.play(ID, json!({ "zone": 1 }));
        let order: Vec<&str> = collect_events!(
            s.events(),
            GameEvent::Rolled { kind: RollKind::Coin, .. } => "coin",
            GameEvent::AddedToHand { .. } => "added"
        );
        assert_eq!(order.first().copied(), Some("coin"));
        assert!(order.contains(&"added"));
    }
}
