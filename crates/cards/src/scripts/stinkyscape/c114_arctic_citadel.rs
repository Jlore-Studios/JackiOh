//! S #114 Arctic Citadel (SPEC §8.10 row 114): (4) Unit, Human, Epic, 4/4 → 8/8, of the Stinkyscape set.
//!   Base:    "Cry: Fuse {cards|random card|random cards} in your exile into this." (cards 5)
//!   Radiant: "Cry: Fuse {cards|random card|random cards} in both exiles into this." (cards 5)
//! Engine: Cry (R1): `fuse_cards` (R77, R102): since issue #5382 (R5382001) the declared `cards` of the cards in
//! its controller's exile pile (the Radiant face: both exiles, its controller's first), drawn at random inside
//! the effect (`ingredient_count`) and kept oldest first, fused into this card in one Fuse, this card kept:
//! summed stats, the union of keywords, the scripts concatenated, its cost R77's; with that many or fewer
//! there, every one of them, with no draw. The exiled cards cease to exist (R77), the exile counter unchanged
//! (R55). An empty exile, nothing. Through v0.7.0 it fused every card there (`script_before_5382`, R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-114";

/// One face: `both` reads both exiles; `every` fuses every card there, as through v0.7.0, else the declared
/// `cards` at random (R5382001).
fn citadel(both: bool, every: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let Some(me) = ctx.self_.as_ref().map(|me| me.id.clone()) else {
                return Vec::new();
            };
            let mut sides = vec![ctx.controller];
            if both {
                sides.push(opponent_of(ctx.controller));
            }
            let ingredients: Vec<String> = sides
                .into_iter()
                .flat_map(|player| zone_cards(ctx.state, player, OffFieldZone::Exile))
                .map(|card| card.id)
                .collect();
            if ingredients.is_empty() {
                return Vec::new();
            }
            vec![fuse_cards(FuseCardsArgs {
                instance_ids: Some(ingredients),
                target_instance_id: Some(me),
                ingredient_count: (!every).then(|| param(&*ctx, "cards")),
                ..FuseCardsArgs::default()
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: citadel(false, false),
        radiant: citadel(true, false),
    }
}

/// R767000: the scripts through v0.7.0, which fused every exiled card (issue #5382). `KEPT_SCRIPTS` folds those
/// replays under it.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: citadel(false, true),
        radiant: citadel(true, true),
    }
}

// S #114 Arctic Citadel — SPEC §8.10 row 114, BUILD M12 row S 114 (R1, R77).
#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const VANILLA: &str = "core-008"; // Mr. Vanilla
    const TIMMY: &str = "core-011"; // Tempo Timmy: Rush and First Strike.
    const MENACE: &str = "core-019"; // Midrange Menace: Taunt
    const FILLER: &str = "core-005";

    fn exiles(radiant: bool, mine: Value, theirs: Value) -> Scenario {
        seeded("s114", radiant, mine, theirs)
    }

    fn seeded(seed: &str, radiant: bool, mine: Value, theirs: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                "exile": mine,
                "library": filler(4),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "exile": theirs, "library": filler(4) },
        }))
    }

    fn citadel(s: &Scenario) -> CardInstance {
        s.unit_at(P1, 1)
    }

    #[test]
    fn r77_its_cry_fuses_your_exile_into_it_summing_stats_and_joining_keywords() {
        let mut s = exiles(false, json!([VANILLA, TIMMY]), json!([MENACE]));
        s.play(ID, json!({ "zone": 1 }));
        let fused = citadel(&s);
        s.expect_stats(&fused, json!({ "attack": 11, "health": 11 }));
        assert!(unit_has(s.state(), &fused, KeywordKind::FirstStrike));
        assert!(s.pile(P1, "exile").is_empty(), "the exiled cards cease to exist");
        assert_eq!(s.pile(P2, "exile").len(), 1, "the opponent's exile stays");
    }

    #[test]
    fn r77_an_empty_exile_changes_nothing() {
        let mut s = exiles(false, json!([]), json!([MENACE]));
        s.play(ID, json!({ "zone": 1 }));
        let me = citadel(&s);
        assert_eq!(me.def_id, ID);
        s.expect_stats(&me, json!({ "attack": 4, "health": 4 }));
        assert_eq!(s.pile(P2, "exile").len(), 1);
    }

    /// R5382001: with more than `cards` (5) there, five of them, drawn at random, are fused and the rest stay.
    #[test]
    fn r5382001_with_more_than_five_it_fuses_five_and_the_rest_stay() {
        let exiled = json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, TIMMY]);
        let mut seen_timmy = [false; 2];
        for seed in 0..20 {
            let mut s = seeded(&format!("s114-five-{seed}"), false, exiled.clone(), json!([MENACE]));
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(s.pile(P1, "exile").len(), 2, "two of the seven stay");
            let fused = citadel(&s);
            let timmy_in = unit_has(s.state(), &fused, KeywordKind::FirstStrike);
            seen_timmy[usize::from(timmy_in)] = true;
            // Citadel 4, then five of the six Mr. Vanillas (4 each) and Tempo Timmy (3).
            let attack = if timmy_in { 4 + 4 * 4 + 3 } else { 4 + 5 * 4 };
            assert_eq!(s.stats(&fused).attack, attack, "seed {seed}");
        }
        assert_eq!(seen_timmy, [true, true], "the draw varies");
    }

    #[test]
    fn r275_radiant_8_8_fuses_both_exiles() {
        let mut s = exiles(true, json!([VANILLA]), json!([MENACE]));
        s.play(ID, json!({ "zone": 1 }));
        let fused = citadel(&s);
        // R77: a Radiant kept card wears the fused Radiant face, every ingredient's Radiant stats summed:
        s.expect_stats(&fused, json!({ "attack": 38, "health": 38 }));
        assert!(unit_has(s.state(), &fused, KeywordKind::Taunt));
        assert!(s.pile(P1, "exile").is_empty());
        assert!(s.pile(P2, "exile").is_empty());
    }
}
