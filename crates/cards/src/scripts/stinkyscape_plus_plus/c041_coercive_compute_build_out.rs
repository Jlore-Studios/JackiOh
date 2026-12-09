//! SPEC §8.15 S++ #41 Coercive Compute Build Out (R2, R4693000, R4751000, R5684001).
//! Cast on draw, a GIGA Crater Datacenter; base Overloads.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-041";

const DATACENTER: &str = "classicplus-078";

fn build_out(radiant: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            cast_on_draw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            let mut effects = vec![summon(SummonArgs {
                def_id: Some(DATACENTER.to_string()),
                radiant: Some(radiant),
                giga: Some(true),
                arrives_with: Some(vec![Keyword::Crater]),
                ..SummonArgs::default()
            })];
            if !radiant {
                effects.push(next_turn_mana(json_as(
                    json!({ "amount": -param(&*ctx, "mana") }),
                )));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: build_out(false),
        radiant: build_out(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const DATACENTER: &str = "classicplus-078";
    const FILLER: &str = "core-005";
    const OVERLOAD: i32 = 2;

    fn on_top(radiant: bool) -> Scenario {
        let mut library = vec![json!({ "def": ID, "radiant": radiant })];
        library.extend(vec![json!(FILLER); 6]);
        let mut s = scenario(json!({
            "p1": { "library": library },
            "p2": { "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn drawn(radiant: bool) -> Scenario {
        let mut s = on_top(radiant);
        crate::next_turn_of(&mut s, P1);
        s
    }

    fn datacenter_of(s: &Scenario, player: PlayerId) -> Option<CardInstance> {
        (1..=BACKROW_ZONES)
            .filter_map(|lane| s.backrow(player, lane))
            .find(|card| card.def_id == DATACENTER)
    }

    fn datacenter(s: &Scenario) -> CardInstance {
        must(
            datacenter_of(s, P1),
            "a Claude's Datacenter in the caster's backrow",
        )
    }

    fn summoned_with_giga_and_crater(s: &Scenario) {
        let landed = datacenter(s);
        assert_eq!(landed.giga, Some(true), "it arrives GIGA");
        assert!(
            has_keyword(&s.stats(&landed).keywords, KeywordKind::Crater),
            "it arrives with Crater"
        );
    }

    mod base {
        use super::*;

        #[test]
        fn r2_drawn_it_summons_a_claudes_datacenter_with_giga_and_crater() {
            summoned_with_giga_and_crater(&drawn(false));
        }

        #[test]
        fn r4693000_the_datacenters_crater_locks_the_zone_it_lands_in() {
            let s = drawn(false);
            let landed = datacenter(&s);
            let Zone::Field { row, lane, .. } = &landed.zone else {
                panic!("the Datacenter is on the field");
            };
            assert!(is_locked(
                s.state(),
                ZoneSlot {
                    player: P1,
                    row: *row,
                    lane: *lane
                }
            ));
        }

        #[test]
        fn r2_it_is_cast_as_it_is_drawn_and_never_reaches_the_hand() {
            let mut s = drawn(false);
            assert!(!crate::def_ids(&s.hand(P1)).contains(&ID.to_string()));
            s.expect_in_zone(ID, "graveyard");
        }

        #[test]
        fn r4751000_it_overloads_2_so_the_casters_next_turn_has_2_less_mana() {
            let mut s = drawn(false);
            assert_eq!(s.state().players.p1.mana.next_turn_mod, -OVERLOAD);
            crate::next_turn_of(&mut s, P1);
            let mana = s.state().players.p1.mana;
            assert_eq!(mana.current, mana.max - OVERLOAD);
        }

        #[test]
        fn r4751000_the_overload_is_the_casters_alone() {
            let s = drawn(false);
            assert_eq!(s.state().players.p2.mana.next_turn_mod, 0);
        }

        #[test]
        fn the_base_datacenter_is_not_radiant() {
            assert!(!datacenter(&drawn(false)).radiant);
        }

        #[test]
        fn nothing_is_summoned_on_the_opponents_side() {
            assert!(datacenter_of(&drawn(false), P2).is_none());
        }

        #[test]
        fn reads_its_mana_param() {
            let mut s = on_top(false);
            set_param(s.card_mut(ID), "mana", 1);
            crate::next_turn_of(&mut s, P1);
            assert_eq!(s.state().players.p1.mana.next_turn_mod, -1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r2_drawn_it_summons_a_radiant_datacenter_with_giga_and_crater() {
            let s = drawn(true);
            summoned_with_giga_and_crater(&s);
            assert!(datacenter(&s).radiant);
        }

        #[test]
        fn r4751000_it_overloads_nothing_and_the_next_turn_is_whole() {
            let mut s = drawn(true);
            assert_eq!(s.state().players.p1.mana.next_turn_mod, 0);
            crate::next_turn_of(&mut s, P1);
            let mana = s.state().players.p1.mana;
            assert_eq!(mana.current, mana.max);
        }
    }

    #[test]
    fn r5684001_played_into_a_backrow_with_no_room_it_still_overloads() {
        let spell = json!({ "def": "stand-in (1) Field Spell", "faceUp": true });
        let full = vec![spell; usize::try_from(BACKROW_ZONES).unwrap_or_default()];
        let mut s = crate::weapon_board(
            "spp-041-r5684001",
            json!({ "hand": [ID], "backrow": full, "mana": 10 }),
            json!({}),
        );
        s.play(ID, json!({}));
        assert!(datacenter_of(&s, P1).is_none(), "no four zones, no Datacenter");
        assert_eq!(s.state().players.p1.mana.next_turn_mod, -OVERLOAD);
    }
}
