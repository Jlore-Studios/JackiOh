//! SPEC §8.17 PB #14 Bulwark Totem (R8363000, R1420, R2197001, R9070000, R767000).
//! An aura (§10.4 layer 5) over §3.1's adjacency of the Totem's own zones, reached as TG #21 Flame Tongue
//! Totem's is: a GIGA or wide Unit is in every lane it fills, on either side of the aura (R9070000).

use jackioh_engine::giga::adjacent_slots;
use jackioh_engine::prelude::*;

use crate::scripts::training_grounds::c021_flame_tongue_totem::reach;

pub const ID: &str = "puzzlebox-014";

type Beside = fn(&GameState, &CardInstance) -> Vec<ZoneSlot>;
type Lanes = fn(&CardInstance) -> Vec<i32>;

/// `history.rs` builds the script kept for replays from before #9070 over its own readers (R767000).
pub(crate) fn guards(beside: Beside, lanes: Lanes) -> CardScripts {
    let base = Script {
        aura: Some(aura_hook(move |a| {
            vec![AuraEntry {
                applies: Box::new(reach(a, beside, lanes)),
                mod_: StatMod {
                    keywords: Some(vec![Keyword::Taunt]),
                    ..StatMod::default()
                },
            }]
        })),
        ..Script::default()
    };
    // The same script: the Radiant face adds stats and Armor, catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    guards(adjacent_slots, lanes_of)
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const GIGA_BODY: &str = "stand-in (1) 4/4 GIGA R12/12";
    const MR_WIDE: &str = "vainglorious-071";

    fn row(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "field": [VANILLA, card_spec(ID, radiant), VANILLA, VANILLA],
                "hand": [FILLER],
                "library": crate::filler(2),
            },
            "p2": { "library": crate::filler(2) },
        }))
    }

    fn guards(s: &Scenario) -> Vec<i32> {
        (1..=4)
            .filter(|lane| has_keyword(&s.stats(s.unit_at(P1, *lane)).keywords, KeywordKind::Taunt))
            .collect()
    }

    #[test]
    fn base_the_totem_and_both_neighbors_have_taunt() {
        let s = row(false);
        assert_eq!(guards(&s), vec![1, 2, 3]);
    }

    #[test]
    fn radiant_lends_taunt_too_and_wears_armor() {
        let mut s = row(true);
        assert_eq!(guards(&s), vec![1, 2, 3]);
        let totem = s.unit_at(P1, 2);
        s.expect_stats(&totem, json!({ "attack": 0, "health": 6 }));
        assert!(has_keyword(&s.stats(&totem).keywords, KeywordKind::Armor));
    }

    /// The Totem in `lane` beside p1's `others`, facing p2's `theirs`.
    fn totem_in(radiant: bool, lane: i32, others: Value, theirs: Value) -> Scenario {
        let mut field = vec![json!({ "def": ID, "radiant": radiant, "lane": lane })];
        field.extend(others.as_array().cloned().unwrap_or_default());
        crate::scenario(json!({
            "seed": "bulwark-totem-giga",
            "p1": { "field": field, "hand": [FILLER], "library": crate::filler(2) },
            "p2": { "field": theirs, "hand": [FILLER], "library": crate::filler(2) },
        }))
    }

    fn taunts(s: &Scenario, player: PlayerId, lane: i32) -> bool {
        has_keyword(&s.stats(s.unit_at(player, lane).id.as_str()).keywords, KeywordKind::Taunt)
    }

    #[test]
    fn r9070000_a_giga_beside_the_totem_has_taunt_on_either_side() {
        for radiant in [false, true] {
            // In lanes 1 and 2 the Totem is beside its last lane; in lanes 4 and 5, its first.
            for anchor in [1, 4] {
                let giga = json!([{ "def": GIGA_BODY, "lane": anchor }]);
                let s = totem_in(radiant, 3, giga, json!([]));
                assert!(taunts(&s, P1, anchor), "anchor {anchor}");
            }
        }
    }

    #[test]
    fn r9070000_a_three_lane_unit_beside_the_totem_has_taunt_on_either_side() {
        for radiant in [false, true] {
            for (totem, wide) in [(4, 1), (1, 2)] {
                let others = json!([{ "def": MR_WIDE, "lane": wide }]);
                let mut s = totem_in(radiant, totem, others, json!([]));
                let id = s.unit_at(P1, wide).id;
                crate::stamp_wide(&mut s, &id);
                assert!(taunts(&s, P1, wide), "Totem in lane {totem}");
            }
        }
    }

    #[test]
    fn r9070000_a_giga_totem_guards_the_units_beside_both_its_ends_and_none_further() {
        for radiant in [false, true] {
            let mut s = crate::scenario(json!({
                "seed": "bulwark-totem-is-giga",
                "p1": {
                    "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                    "field": [
                        { "def": VANILLA, "lane": 1 },
                        { "def": VANILLA, "lane": 4 },
                        { "def": VANILLA, "lane": 5 },
                    ],
                    "library": crate::filler(2),
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "library": crate::filler(2) },
            }));
            let totem = s.card(ID).id.clone();
            crate::give_giga(&mut s, &totem);
            s.play(ID, json!({ "zone": 2 }));
            assert_eq!(s.card(&totem).giga, Some(true));
            assert!(taunts(&s, P1, 1), "before its first lane");
            assert!(taunts(&s, P1, 4), "after its last");
            assert!(!taunts(&s, P1, 5), "two lanes past its last");
        }
    }

    #[test]
    fn r9070000_an_enemy_giga_or_one_two_lanes_away_has_no_taunt() {
        for radiant in [false, true] {
            let theirs = json!([{ "def": GIGA_BODY, "lane": 3 }]);
            let s = totem_in(radiant, 3, json!([]), theirs);
            assert!(!taunts(&s, P2, 3), "an enemy GIGA");
            for (totem, giga) in [(4, 1), (2, 4)] {
                let others = json!([{ "def": GIGA_BODY, "lane": giga }]);
                let s = totem_in(radiant, totem, others, json!([]));
                assert!(!taunts(&s, P1, giga), "Totem in lane {totem}");
            }
        }
    }

    #[test]
    fn r9070000_r767000_the_script_kept_from_before_it_reads_the_anchor_lane() {
        crate::under_kept(ID, crate::history::bulwark_totem_before_9070(), || {
            for radiant in [false, true] {
                for (anchor, guarded) in [(1, false), (4, true)] {
                    let giga = json!([{ "def": GIGA_BODY, "lane": anchor }]);
                    let s = totem_in(radiant, 3, giga, json!([]));
                    assert_eq!(taunts(&s, P1, anchor), guarded, "anchor {anchor}");
                }
            }
        });
    }
}
