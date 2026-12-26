//! SPEC §8.12 S+ #52 Airblast Drill (§2.4, §5.1, §6.1, §6.3; R62, R1420, R1840002, R3535000, R3546000, R101,
//! R3549001, R1748003, R391, R767000). At its controller's end of turn (R62) it fills the
//! room in their hand (`room_in`) with finds (R3549001), each a flip (`MINERAL_CHANCE`) between a Mineral (a
//! random Stinkyscape+ Mineral, #44 to #50, the pool naming its set so it reaches them while held, R1420;
//! `costOverride` 0) and a Resource (`gainResources`, R1840002). Radiant fills with Radiant cards. A
//! full hand adds nothing and draws no rng.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-052";

const TRIBUTE_BEFORE_9280: i32 = 1;
/// R3549001: the chance a find is a Mineral rather than a Resource.
const MINERAL_CHANCE: f64 = 0.5;
const MINERAL_COST: i32 = 0;

/// R3549001: one find, a Mineral at cost (0) or a Resource.
fn find(ctx: &mut EffectContext<'_>, radiant: bool) -> [Effect; 2] {
    let mineral = ctx.rng.chance(MINERAL_CHANCE);
    let told = report_chance(ChanceRoll::of(mineral, MINERAL_CHANCE, 0, "A Mineral", "A Resource"));
    let found = if mineral {
        add_random_from_catalog(json_as(json!({
            "query": crate::query::minerals(),
            "costOverride": param_or(&*ctx, "setCost", MINERAL_COST),
            "radiant": radiant,
        })))
    } else {
        gain_resources(json_as(json!({ "count": 1, "radiant": radiant })))
    };
    [told, found]
}

fn drill(radiant: bool, tribute: Option<i32>) -> Script {
    Script {
        static_flags: tribute.map(|count| StaticFlags {
            tribute: Some(count),
            ..StaticFlags::default()
        }),
        end_of_turn: Some(hook(move |ctx| {
            let room = room_in(ctx.state, ctx.controller, OffFieldZone::Hand);
            (0..room).flat_map(|_| find(ctx, radiant)).collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: drill(false, None),
        radiant: drill(true, None),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: drill(false, Some(TRIBUTE_BEFORE_9280)),
        radiant: drill(true, Some(TRIBUTE_BEFORE_9280)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::play_choices::tribute_cost_of;
    use crate::testing::*;
    use jackioh_engine::zones::is_empty;

    fn drilling(radiant: bool, seed: &str, hand: usize) -> Scenario {
        weapon_board(
            seed,
            json!({
                "hand": vec![FILLER; hand],
                "library": filler(6),
                "backrow": [card_spec(ID, radiant)],
            }),
            json!({ "hand": [FILLER], "library": filler(6) }),
        )
    }

    fn to_play(radiant: bool, seed: &str) -> Scenario {
        weapon_board(
            seed,
            json!({
                "hand": [card_spec(ID, radiant)],
                "library": filler(6),
                "field": [VANILLA],
                "mana": 10,
            }),
            json!({ "hand": [FILLER], "library": filler(6) }),
        )
    }

    fn gained(s: &Scenario) -> Vec<CardInstance> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::AddedToHand { player: P1, instance_id, .. } => Some(s.card(instance_id).clone()),
                _ => None,
            })
            .filter(|card| is_mineral(card) || is_resource(s, card))
            .collect()
    }

    fn is_mineral(card: &CardInstance) -> bool {
        crate::card_def(&card.def_id).tags.contains(&Tag::Mineral)
    }

    fn is_resource(s: &Scenario, card: &CardInstance) -> bool {
        crate::resources_in_hand(s, P1).iter().any(|held| held.id == card.id)
    }

    fn check_finds(s: &Scenario, radiant: bool) -> (usize, usize) {
        let (mut minerals, mut resources) = (0, 0);
        for card in gained(s) {
            assert_eq!(card.zone.z(), ZoneName::Hand);
            assert_eq!(card.radiant, radiant, "{}", card.def_id);
            if is_mineral(&card) {
                assert_eq!(effective_cost(s.state(), &card, Default::default()), 0, "{}", card.def_id);
                minerals += 1;
            } else {
                assert!(is_resource(s, &card), "{}", card.def_id);
                resources += 1;
            }
        }
        (minerals, resources)
    }

    #[test]
    fn r3546000_giga_fills_four_zones_and_it_asks_no_tribute() {
        for radiant in [false, true] {
            let mut s = to_play(radiant, "s52-giga");
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), 0);
            s.play(ID, json!({ "zone": 2 }));
            assert_eq!(s.card(ID).giga, Some(true));
            for (row, lane) in [(Row::Units, 2), (Row::Units, 3), (Row::Backrow, 2), (Row::Backrow, 3)] {
                assert!(
                    !is_empty(s.state(), ZoneSlot { player: P1, row, lane }),
                    "{row} {lane} is filled by the drill"
                );
            }
            assert!(is_empty(s.state(), ZoneSlot { player: P1, row: Row::Units, lane: 4 }));
        }
    }

    /// R767000, R101, R3546000: before #9280 one Unit paid it, and its zone was the drill's to fill.
    #[test]
    fn r767000_the_script_kept_before_9280_needs_tribute_1_and_the_tribute_frees_a_zone() {
        for radiant in [false, true] {
            crate::under_kept(ID, script_before_9280(), || {
                let mut s = to_play(radiant, "s52-tribute");
                assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE_BEFORE_9280);
                s.expect_refused(|s| s.play(ID, json!({ "zone": 1 })));
                let unit = s.unit_at(P1, 1).id;
                s.play(ID, json!({ "zone": 1, "tributes": [unit.as_str()] }));
                s.expect_in_zone(ID, "field");
                s.expect_in_zone(unit.as_str(), "graveyard");
            });
        }
    }

    const SPECTRE: &str = "stinkyscapeplus-106";

    /// R391, R3546000: tributing Spectre empties all four zones it covers, so the drill may anchor in
    /// lane 1 or 2 over them.
    #[test]
    fn r391_r3546000_tributing_spectre_frees_all_four_zones_it_covers_for_the_drill() {
        // The Tribute it asked before #9280 (R767000).
        crate::under_kept(ID, script_before_9280(), || {
            let mut s = weapon_board(
                "s52-tribute-a-giga",
                json!({
                    "hand": [ID],
                    "library": filler(6),
                    "field": [{ "def": SPECTRE, "lane": 1 }, { "def": "core-008", "lane": 4 }],
                    "mana": 10,
                }),
                json!({ "hand": [FILLER], "library": filler(6) }),
            );
            let spectre = s.unit_at(P1, 1).id;
            let drill = s.card(ID).id.clone();
            let lanes: Vec<i32> = s
                .plays_of(&drill)
                .into_iter()
                .filter_map(|play| match play {
                    ActionBody::Play { zone: Some(zone), tributes: Some(tributes), .. }
                        if tributes == [spectre.clone()] =>
                    {
                        Some(zone.lane)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(lanes, vec![1, 2], "tributing Spectre offers the lanes it covered");
            s.play(ID, json!({ "zone": 1, "tributes": [spectre.as_str()] }));
            s.expect_in_zone(ID, "field");
            s.expect_in_zone(spectre.as_str(), "graveyard");
            assert_eq!(s.card(ID).giga, Some(true));
        });
    }

    mod base {
        use super::*;

        #[test]
        fn r3549001_end_of_turn_fills_the_hand_with_minerals_that_cost_0_and_resources() {
            let mut minerals = 0;
            let mut resources = 0;
            for i in 0..30 {
                let mut s = drilling(false, &format!("s52-fill-{i}"), 3);
                s.end_turn();
                assert_eq!(s.hand(P1).len(), HAND_CAP as usize, "the hand is full");
                assert_eq!(gained(&s).len(), HAND_CAP as usize - 3);
                let (m, r) = check_finds(&s, false);
                minerals += m;
                resources += r;
            }
            assert!(minerals > 30 && resources > 30, "{minerals} Minerals, {resources} Resources");
        }

        #[test]
        fn r3549001_an_empty_hand_fills_to_the_cap_and_nothing_burns() {
            let mut s = drilling(false, "s52-empty", 0);
            s.end_turn();
            assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
            assert!(!s.last_events().iter().any(|event| matches!(event, GameEvent::Burned { .. })));
        }

        #[test]
        fn a_full_hand_gains_nothing() {
            let mut s = drilling(false, "s52-full", HAND_CAP as usize);
            s.end_turn();
            assert!(gained(&s).is_empty());
            assert!(!s.last_events().iter().any(|event| matches!(event, GameEvent::Burned { .. })));
            assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
        }

        #[test]
        fn only_at_the_end_of_its_controllers_turn() {
            let mut s = drilling(false, "s52-turns", 3);
            s.end_turn();
            assert!(!gained(&s).is_empty());
            s.end_turn();
            assert!(gained(&s).is_empty(), "the opponent's end of turn adds nothing");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3549001_it_fills_the_hand_with_radiant_cards() {
            let mut minerals = 0;
            let mut resources = 0;
            for i in 0..30 {
                let mut s = drilling(true, &format!("s52-rfill-{i}"), 3);
                s.end_turn();
                assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
                let (m, r) = check_finds(&s, true);
                minerals += m;
                resources += r;
            }
            assert!(minerals > 30 && resources > 30, "{minerals} Minerals, {resources} Resources");
        }
    }
}
