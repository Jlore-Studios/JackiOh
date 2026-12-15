//! S #114 Arctic Citadel (SPEC §8.10 row 114; R1, R55, R77, R102, R5382001, R767000, R275).
//! Cry (R1): `fuse_cards` fuses the declared `cards` of its controller's exile (Radiant: both exiles,
//! its controller's first), drawn at random inside the effect (`ingredient_count`) and kept oldest
//! first, into this card in one Fuse; with that many or fewer there, every one, no draw. The exiled
//! cards cease to exist, the exile counter unchanged (R55).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-114";

/// One face: `both` reads both exiles; `every` fuses every card there (`script_before_5382`), else `cards` at random (R5382001).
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

/// R767000: through v0.7.0 it fused every exiled card.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: citadel(false, true),
        radiant: citadel(true, true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const VANILLA: &str = "core-008";
    const TIMMY: &str = "core-011"; // Tempo Timmy: Rush and First Strike.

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

    /// R5382001: with more than `cards` (5) there, five drawn at random are fused and the rest stay.
    #[test]
    fn r5382001_with_more_than_five_it_fuses_five_and_the_rest_stay() {
        let exiled = json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, TIMMY]);
        let mut seen_timmy = [false; 2];
        for seed in 0..20 {
            let mut s = seeded(
                &format!("s114-five-{seed}"),
                false,
                exiled.clone(),
                json!([MENACE]),
            );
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

    /// R767000, R5382001: the kept script (through v0.7.0) fuses every exiled card, seven of them here.
    #[test]
    fn r767000_the_kept_before_5382_script_fuses_every_exiled_card() {
        crate::under_kept(ID, super::script_before_5382(), || {
            let exiled = json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, TIMMY]);
            let mut s = seeded("s114-kept", false, exiled, json!([MENACE]));
            s.play(ID, json!({ "zone": 1 }));
            assert!(s.pile(P1, "exile").is_empty(), "every one is fused");
            assert_eq!(s.pile(P2, "exile").len(), 1, "the opponent's exile stays");
            s.expect_stats(citadel(&s), json!({ "attack": 4 + 6 * 4 + 3 }));
        });
    }

    /// R5382001: `cards` is read on the Cry.
    #[test]
    fn r5382001_cards_reads_through_param() {
        let exiled = json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA]);
        let mut s = seeded("s114-param", false, exiled, json!([]));
        set_param(s.card_mut(ID), "cards", 6);
        s.play(ID, json!({ "zone": 1 }));
        assert_eq!(s.pile(P1, "exile").len(), 1, "six of the seven fused");
    }

    /// R5382001: the Radiant face draws its five from both exiles together, never five from each.
    #[test]
    fn r5382001_radiant_draws_five_from_both_exiles_together() {
        let four = json!([VANILLA, VANILLA, VANILLA, VANILLA]);
        for seed in 0..10 {
            let mut s = seeded(&format!("s114-both-{seed}"), true, four.clone(), four.clone());
            s.play(ID, json!({ "zone": 1 }));
            let left = s.pile(P1, "exile").len() + s.pile(P2, "exile").len();
            assert_eq!(left, 3, "seed {seed}: five of the eight fused");
        }
    }

    #[test]
    fn r275_radiant_8_8_fuses_both_exiles() {
        let mut s = exiles(true, json!([VANILLA]), json!([MENACE]));
        s.play(ID, json!({ "zone": 1 }));
        let fused = citadel(&s);
        // R77: a Radiant kept card wears the fused Radiant face, every ingredient's Radiant stats summed.
        s.expect_stats(&fused, json!({ "attack": 38, "health": 38 }));
        assert!(unit_has(s.state(), &fused, KeywordKind::Taunt));
        assert!(s.pile(P1, "exile").is_empty());
        assert!(s.pile(P2, "exile").is_empty());
    }
}
