//! SPEC §8.10 Stinkyscape 158 Stratos Swarm (R1860008, R4440051, R386, R2248000, R1839000, R767000, R2657006, R6510006).
//! One summon of Stinkyscape #68 Stratos per Stratos counted (R386), each into the caster's leftmost open unit
//! zone in turn (R64), a Dormant card's zone not one (R1839000), and once the unit row is full, as Stratos
//! flies, into the leftmost open backrow zone (R2248000), as Drone Core III's summons go; a summon with no
//! zone left is lost. Each is a summoned card of its own definition, no Cry (R1), no token; Radiant
//! `radiant: true`. None is a Starship Piece. A Spell's resolution hangs off `cry` (Core #5's shape).
//! `script_v0_6_9n` keeps the `fill_board` version (R767000). R6510006: since issue #6510 the count is drawn
//! from the match rng between the declared `least` and `most`, 5 to 8, each as likely; on an older definition
//! it summons the declared `stratos`, seven, as before, so no script is kept (R2657006).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-158";

/// S #68 Stratos.
const STRATOS: &str = "stinkyscape-068";

/// R6510006: between the declared `least` and `most` at random, each count as likely. R2657006: an older
/// definition declares `stratos` and no `most`, so a replay summons its `stratos` and draws nothing.
fn swarm(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let least = param_or(&*ctx, "least", param_or(&*ctx, "stratos", 0));
            let spread = (param_or(&*ctx, "most", least) - least).max(0);
            let count = least + (spread > 0).then(|| ctx.rng.int(spread + 1)).unwrap_or(0);
            (0..count)
                .map(|_| summon(json_as(json!({ "defId": STRATOS, "radiant": radiant }))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: swarm(false),
        radiant: swarm(true),
    }
}

/// R767000: through v0.6.9n it filled its caster's board; `KEPT_SCRIPTS` replays those.
pub fn script_v0_6_9n() -> CardScripts {
    let fill = |radiant: bool| Script {
        cry: Some(hook(move |_ctx| {
            vec![fill_board(json_as(
                json!({ "defId": STRATOS, "radiant": radiant }),
            ))]
        })),
        ..Script::default()
    };
    CardScripts {
        base: fill(false),
        radiant: fill(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SWARM: &str = "stinkyscape-158";
    const STRATOS: &str = "stinkyscape-068";
    const ANCHOR: &str = "core-010"; // Rapid Replenish: a Spell (§2.5)
    const WELL: &str = "core-006";
    /// The count the tests below pin, `least` and `most` both (R6510006).
    const SUMMONS: usize = 7;
    const LEAST: usize = 5;
    const MOST: usize = 8;

    fn row(s: &Scenario) -> Vec<Option<String>> {
        (1..=5)
            .map(|lane| s.unit(PlayerId::P1, lane).map(|unit| unit.def_id))
            .collect()
    }

    fn backrow(s: &Scenario) -> Vec<Option<String>> {
        (1..=5)
            .map(|lane| s.backrow(PlayerId::P1, lane).map(|card| card.def_id))
            .collect()
    }

    fn summoned(s: &Scenario) -> usize {
        s.events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Summoned { .. }))
            .count()
    }

    /// The Swarm in hand, its count pinned to `SUMMONS` (R6510006).
    fn holding(radiant: bool, field: Value, back: Value) -> Scenario {
        let mut s = holding_on("stratos-swarm", radiant, field, back);
        set_param(s.card_mut(SWARM), "least", SUMMONS as i32);
        set_param(s.card_mut(SWARM), "most", SUMMONS as i32);
        s
    }

    fn holding_on(seed: &str, radiant: bool, field: Value, back: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": SWARM, "radiant": radiant }, ANCHOR],
                "mana": 10,
                "field": field,
                "backrow": back,
                "library": filler(4),
            },
            "p2": { "hand": [ANCHOR], "library": filler(4) },
        }))
    }

    #[test]
    fn r1860008_the_swarm_prints_the_name_stinkyscape_68_carries() {
        crate::register_all();
        let stratos = crate::card_def(STRATOS);
        let swarm = crate::card_def(SWARM);
        assert_eq!(stratos.name, "Stratos");
        assert_eq!(
            swarm.base.text,
            format!("Summon {{least}} to {{most}} {}, at random.", stratos.name)
        );
        assert_eq!(
            swarm.radiant.text,
            format!(
                "Summon {{least}} to {{most}} Radiant {}, at random.",
                stratos.name
            )
        );
    }

    mod base {
        use super::*;

        #[test]
        fn r4440051_r2248000_summons_seven_the_open_unit_zones_first_then_the_backrow_no_cry() {
            let mut s = holding(false, json!([VANILLA]), json!([]));
            s.play(SWARM, json!({}));

            let lanes = row(&s);
            assert_eq!(lanes[0], Some(VANILLA.to_string()));
            for lane in lanes.iter().skip(1) {
                assert_eq!(lane, &Some(STRATOS.to_string()));
            }
            // Four into the unit row, the other three into the leftmost backrow zones (R2248000).
            let stratos = Some(STRATOS.to_string());
            assert_eq!(
                backrow(&s),
                vec![stratos.clone(), stratos.clone(), stratos, None, None],
                "it flies"
            );
            assert_eq!(summoned(&s), SUMMONS);
            // Each summoned Stratos is base, a 3/1 Flying Ranged Unit and no Starship Piece.
            let token = s.unit(PlayerId::P1, 2).expect("a Stratos");
            assert!(!token.radiant);
            s.expect_stats(token.id.as_str(), json!({ "attack": 3, "health": 1 }));
            let keywords = s.stats(token.id.as_str()).keywords;
            assert!(has_keyword(&keywords, KeywordKind::Flying));
            assert!(has_keyword(&keywords, KeywordKind::Ranged));
            assert!(!has_keyword(&keywords, KeywordKind::StarshipPiece));
        }

        #[test]
        fn r4440051_a_board_with_room_for_fewer_takes_what_fits_and_the_rest_are_lost() {
            let full = json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA]);
            let mut s = holding(false, full.clone(), json!([WELL, WELL, WELL]));
            s.play(SWARM, json!({}));
            for lane in row(&s) {
                assert_eq!(lane, Some(VANILLA.to_string()));
            }
            let stratos = Some(STRATOS.to_string());
            let well = Some(WELL.to_string());
            assert_eq!(
                backrow(&s),
                vec![well.clone(), well.clone(), well, stratos.clone(), stratos]
            );
            assert_eq!(summoned(&s), 2, "two zones were open: the other five are lost");

            let mut s = holding(false, full, json!([WELL, WELL, WELL, WELL, WELL]));
            s.play(SWARM, json!({}));
            assert_eq!(summoned(&s), 0, "nothing summoned");
            s.expect_in_zone(SWARM, "graveyard");
        }

        #[test]
        fn r6510006_it_summons_5_to_8_each_count_drawn() {
            let mut counts = [0usize; MOST + 1];
            for n in 0..40 {
                let mut s = holding_on(&format!("r6510006-swarm-{n}"), false, json!([]), json!([]));
                s.play(SWARM, json!({}));
                counts[summoned(&s)] += 1;
            }
            assert_eq!(counts[..LEAST].iter().sum::<usize>(), 0, "{counts:?}");
            assert!(counts[LEAST..].iter().all(|seen| *seen > 0), "{counts:?}");
        }

        #[test]
        fn r386_r6510006_least_and_most_read_through_param() {
            let mut s = holding(false, json!([]), json!([]));
            set_param(s.card_mut(SWARM), "least", 3);
            set_param(s.card_mut(SWARM), "most", 3);
            s.play(SWARM, json!({}));
            let stratos = Some(STRATOS.to_string());
            assert_eq!(
                row(&s),
                vec![stratos.clone(), stratos.clone(), stratos, None, None]
            );
            assert_eq!(summoned(&s), 3);
        }

        #[test]
        fn a_stratos_that_dies_fuses_nothing() {
            let mut s = scenario(json!({
                "p1": { "hand": [SWARM, HIT_JOB, ANCHOR], "mana": 10, "field": [VANILLA], "library": filler(4) },
                "p2": { "hand": [ANCHOR], "library": filler(4) },
            }));
            s.play(SWARM, json!({}));
            let token = s.unit_at(PlayerId::P1, 2);
            s.play(HIT_JOB, json!({ "targets": pick::instance(&token) }));
            s.expect_in_zone(&token, "graveyard");
            assert!(
                dormant_starship_of(s.state(), PlayerId::P1).is_none(),
                "no Dormant Starship"
            );
        }

        #[test]
        fn r1839000_a_dormant_cards_zone_is_not_summoned_into() {
            crate::register_all();
            // A Dormant Unit in lane 2 (a Dormant Starship stands in the backrow, R2249000).
            let mut s = holding(
                false,
                json!([VANILLA, { "def": VANILLA, "lane": 2, "slumber": { "turns": 2 } }]),
                json!([]),
            );
            let dormant = s.unit_at(PlayerId::P1, 2).id;
            assert!(is_slumbering(s.card(dormant.as_str())));
            s.play(SWARM, json!({}));

            let lanes = row(&s);
            assert_eq!(lanes[0], Some(VANILLA.to_string()));
            assert_eq!(
                s.unit_at(PlayerId::P1, 2).id,
                dormant,
                "lane 2 still tops with the Dormant card"
            );
            let slot = ZoneSlot {
                player: PlayerId::P1,
                row: Row::Units,
                lane: 2,
            };
            assert_eq!(
                pile_at(s.state(), slot).map(|pile| pile.len()),
                Some(1),
                "no Stratos stacked onto it"
            );
            for lane in lanes.iter().skip(2) {
                assert_eq!(lane, &Some(STRATOS.to_string()));
            }
            assert_eq!(summoned(&s), SUMMONS, "three in the units, four in the backrow");
        }

        #[test]
        fn r2657006_r6510006_on_the_definition_before_6510_it_summons_its_declared_seven() {
            let old = |def: &mut CardDef| {
                def.params = Some(json_as(json!([
                    { "key": "stratos", "base": 7, "radiant": 7, "better": "up", "step": 1, "min": 1 },
                ])));
            };
            crate::under_kept_as(SWARM, script(), old, || {
                for n in 0..4 {
                    let mut s = holding_on(&format!("r6510006-swarm-kept-{n}"), false, json!([]), json!([]));
                    s.play(SWARM, json!({}));
                    assert_eq!(summoned(&s), SUMMONS);
                }
            });
        }

        #[test]
        fn r767000_the_script_kept_for_v0_6_9n_fills_the_board() {
            crate::under_kept(SWARM, script_v0_6_9n(), || {
                let mut s = holding(false, json!([VANILLA]), json!([]));
                s.play(SWARM, json!({}));
                assert_eq!(backrow(&s), vec![Some(STRATOS.to_string()); 5]);
                assert_eq!(summoned(&s), 9, "four units and five in the backrow");
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4440051_radiant_summons_seven_radiant_stratos() {
            let mut s = holding(true, json!([VANILLA]), json!([]));
            s.play(SWARM, json!({}));

            for lane in 2..=5 {
                let token = s.unit(PlayerId::P1, lane).expect("a Radiant Stratos");
                assert_eq!(token.def_id, STRATOS);
                assert!(token.radiant, "lane {lane} is Radiant");
            }
            for lane in 1..=3 {
                let token = s
                    .backrow(PlayerId::P1, lane)
                    .expect("a Radiant Stratos in the backrow");
                assert!(token.radiant, "backrow {lane} is Radiant");
            }
            assert_eq!(summoned(&s), SUMMONS);
            let token = s.unit(PlayerId::P1, 2).expect("a Stratos");
            s.expect_stats(token.id.as_str(), json!({ "attack": 6, "health": 2 }));
        }
    }
}
