//! SPEC §8.16 VG #4.3 Mid Mobile Loser (R5865100, R7780001, R1440, R987, R2652001).
//! One luck-based coin, as C+ #19.3's: its own Lucky and its controller's Luck flip extra times, and the coin is
//! shown before what it decided (R2652001). "Spend ICE on the game" and "spend Glory" are VG #98 ICE and VG #99
//! Glory, added to its controller's hand; the Radiant face adds them Radiant (R7780001).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-004-3";

const ICE: &str = "vainglorious-098";
const GLORY: &str = "vainglorious-099";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            // R1440, R987: the card's own Lucky wherever its Cry runs, plus its controller's Luck.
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
        crate::register_all();
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant_face }, FILLER], "library": DECK },
            "p2": { "hand": [FILLER], "library": DECK },
        }))
    }

    /// A game whose next coin lands `heads`.
    fn landing(heads: bool, radiant_face: bool) -> Scenario {
        let seed = seed_where("mid-mobile-loser", |seed| {
            let s = seated(radiant_face, seed);
            Rng::new(&s.state().seed, s.state().rng_cursor).coin() == heads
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
