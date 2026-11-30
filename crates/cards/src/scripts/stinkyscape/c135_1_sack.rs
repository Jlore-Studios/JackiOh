//! S #135.1 Sack (SPEC §7, §8.10 row 135.1; R1850003, R5347000): (1) Unit, Token (printed Common),
//! 0/4 → 0/8, of the Stinkyscape set.
//!   Base:    "Can't Defend / Death: Summon the Unit stuffed into this."
//!   Radiant: "Can't Defend, Brittle 1 / Death: Summon the Unit stuffed into this."
//! Engine: a holder (R1850003): the Unit S #135 Sacked stuffs into it waits in `state.held`, held `at_death`
//! since issue #5347 (R5347000). Its Death (`summon_held_beneath`) summons that Unit for the Sack's
//! controller, R64's zone, summoning sick, no Cry (R1), or exiles it with no zone open; a Sack that leaves
//! the field any other way (Bounced, exiled, transformed or held itself) or dies with its Death off leaves
//! the Unit exiled at the next state check. A Sack holding nothing summons nothing. Can't Defend (R2657000),
//! catalog data on both faces since #3142: a Sack is never in Defense Position. Radiant: Brittle 1 (R638),
//! catalog data: it crumbles, a destroy, at its controller's next start of turn, and its Death releases its
//! Unit. Declares no numbers. Before issue #5347 its Unit came back however it left the field (R1875005)
//! and it had no text of its own to run, which `script_kept_5347` keeps for those replays (R767000).

use jackioh_engine::effects::summon_held_beneath;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-135-1";

/// R2476000: after "the Unit stuffed into it", the card held beneath it on its stay now (`held_beneath`), by name
/// ("Radiant " before a Radiant one), or the dash when it holds none. On the field, to both seats: only
/// a face-up permanent is held (R1850003), and the hold was public.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let held = held_beneath(ctx.state, ctx.self_);
        vec![card_preview(
            ctx.state,
            "the Unit stuffed into it",
            held.first().map(|card| (card.def_id.as_str(), card.radiant)),
        )]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        preview: Some(preview()),
        // R5347000: "Death: Summon the Unit stuffed into this."
        death: Some(hook(|_ctx| vec![summon_held_beneath()])),
        ..Script::default()
    };
    // The Radiant face's 0/8 and Brittle 1 are catalog data: the same script.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000, R1875005: before issue #5347 the engine released its Unit however it left the field, so the
/// Sack ran no text of its own; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_kept_5347() -> CardScripts {
    let base = Script {
        preview: Some(preview()),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// S #135.1 Sack — SPEC §7, BUILD M12 row S 135.1 (R638).
#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;

    const SACKED: &str = "stinkyscape-135";
    const FILLER: &str = "core-005"; // Stockpile: a Spell, a card in hand, so no turn ends by itself
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const SORCERER: &str = "core-068"; // Twisted Sorcerer: "Cry: Deal 4 damage."
    const HIT_JOB: &str = "core-016"; // Hit Job: "Destroy a Unit."
    const FLOOD: &str = "core-017"; // Flood: "Bounce all Units."
    const COLLATERAL: &str = "core-034"; // Collateral Damage: "Exile a permanent and a random card …"
    const POLYMORPH: &str = "meditative-024"; // Polymorph: "Transform a Unit into a Sheep Token."

    fn sacked(radiant: bool, p1_field: Value, hand: Value) -> (Scenario, String) {
        let mut s = crate::scenario(json!({
            "seed": "sack",
            "p1": { "hand": [SORCERER, FILLER], "field": p1_field, "library": crate::filler(6), "mana": 10 },
            "p2": {
                "hand": hand,
                "backrow": [{ "def": SACKED, "radiant": radiant, "lane": 1 }],
                "library": crate::filler(6),
            },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let sorcerer = s.card(SORCERER).id.clone();
        s.play(SORCERER, json!({ "zone": 2, "targets": [{ "pick": "hero", "player": "p2" }] }));
        s.end_turn();
        s.state_mut().players[P2].mana.current = 10;
        (s, sorcerer)
    }

    fn sack(s: &Scenario) -> CardInstance {
        [P1, P2]
            .into_iter()
            .flat_map(|player| (1..=5).filter_map(move |lane| s.unit(player, lane)))
            .find(|card| card.def_id == ID)
            .expect("a Sack")
    }

    /// #3142, R2657000: a Sack is never in Defense Position on either face: no switch is offered or allowed,
    /// and one put there is taken back out at the next state check.
    #[test]
    fn r2657000_a_sack_is_never_in_defense_position_on_either_face() {
        for radiant in [false, true] {
            let mut s = crate::scenario(json!({
                "p1": {
                    "hand": [FILLER],
                    "field": [{ "def": ID, "radiant": radiant }, VANILLA],
                    "library": crate::filler(4),
                },
                "p2": { "hand": [FILLER], "library": crate::filler(4) },
            }));
            let sack = s.unit_at(P1, 1).id;
            let plain = s.unit_at(P1, 2).id;
            assert!(has_keyword(&s.stats(sack.as_str()).keywords, KeywordKind::CantDefend), "radiant {radiant}");
            let switches: Vec<String> = legal_actions(s.state(), P1)
                .into_iter()
                .filter_map(|action| match action {
                    ActionBody::SwitchPosition { instance_id, .. } => Some(instance_id),
                    _ => None,
                })
                .collect();
            assert!(!switches.contains(&sack), "radiant {radiant}: {switches:?}");
            assert!(switches.contains(&plain), "a Unit without it may: {switches:?}");
            s.expect_refused_with(|s| s.switch_position(sack.as_str()), "Defense Position");
            // Put there as an effect that ignored the keyword would, then the next state check runs.
            s.card_mut(sack.as_str()).position = Some(Position::Def);
            s.end_turn();
            assert_eq!(s.card(sack.as_str()).position, Some(Position::Atk), "radiant {radiant}");
        }
    }

    /// R2476000: after "the Unit stuffed into it", the Unit it holds by name, to both seats.
    #[test]
    fn r2476000_it_names_the_unit_stuffed_into_it() {
        for radiant in [false, true] {
            let (s, _) = sacked(radiant, json!([]), json!([FILLER]));
            let sack = sack(&s).id;
            let named = vec![("the Unit stuffed into it".to_string(), 1, Some("Twisted Sorcerer".to_string()))];
            assert_eq!(crate::preview_seen(&s, P1, &sack), named, "radiant {radiant}");
            assert_eq!(crate::preview_seen(&s, P2, &sack), named, "radiant {radiant}");
        }
    }

    fn back_for(s: &Scenario, id: &str, player: PlayerId) -> bool {
        let card = s.card(id);
        matches!(card.zone, Zone::Field { player: on, row: Row::Units, .. } if on == player)
            && card.summoned_turn == Some(s.state().turn)
    }

    mod base {
        use super::*;

        #[test]
        fn r5347000_destroyed_its_death_summons_the_unit_for_its_controller_sick_and_with_no_cry() {
            let (mut s, sorcerer) = sacked(false, json!([]), json!([HIT_JOB, FILLER]));
            let sack = sack(&s);
            s.play(HIT_JOB, json!({ "targets": pick::id(&sack.id) }));
            assert!(back_for(&s, &sorcerer, P1));
            s.expect_health(P2, HERO_HEALTH - 4);
            assert!(s.state().held.iter().flatten().next().is_none(), "nothing held any longer");
        }

        /// R5347000: a Sack that leaves the field other than by dying lets its Unit go nowhere: the next
        /// state check exiles it.
        #[test]
        fn r5347000_bounced_or_exiled_it_leaves_the_unit_exiled() {
            for spell in [FLOOD, COLLATERAL] {
                let (mut s, sorcerer) = sacked(false, json!([]), json!([spell, FILLER]));
                let sack = sack(&s);
                if spell == FLOOD {
                    s.play(FLOOD, json!({}));
                } else {
                    s.play(COLLATERAL, json!({ "targets": pick::id(&sack.id) }));
                }
                s.expect_in_zone(sorcerer.as_str(), "exile");
                assert!(s.state().held.iter().flatten().next().is_none(), "{spell}: nothing held");
            }
        }

        /// R5347000: a Sack whose text is off as it dies (a Vanilla one) runs no Death, so its Unit is
        /// exiled with the rest.
        #[test]
        fn r5347000_a_sack_dying_with_its_death_off_leaves_the_unit_exiled() {
            let (mut s, sorcerer) = sacked(false, json!([]), json!([HIT_JOB, FILLER]));
            let sack = sack(&s);
            s.card_mut(sack.id.as_str()).vanilla = true;
            s.play(HIT_JOB, json!({ "targets": pick::id(&sack.id) }));
            s.expect_in_zone(sorcerer.as_str(), "exile");
        }

        /// R767000, R1875005: the scripts kept for the replays before issue #5347 let the Unit go however
        /// the Sack left the field: destroyed, Bounced or exiled, it comes back for the Sack's controller.
        #[test]
        fn r767000_r1875005_the_kept_scripts_release_the_unit_however_the_sack_leaves() {
            for spell in [HIT_JOB, FLOOD, COLLATERAL] {
                let kept = vec![
                    (ID, super::super::script_kept_5347()),
                    (SACKED, crate::scripts::stinkyscape::c135_sacked::script_kept_5347()),
                ];
                crate::under_kept_all(kept, || {
                    let (mut s, sorcerer) = sacked(false, json!([]), json!([spell, FILLER]));
                    let sack = sack(&s);
                    if spell == FLOOD {
                        s.play(FLOOD, json!({}));
                    } else {
                        s.play(spell, json!({ "targets": pick::id(&sack.id) }));
                    }
                    assert!(back_for(&s, &sorcerer, P1), "{spell}");
                });
            }
        }

        /// R5347000: a transformed Sack has left the field without dying, so its Unit is exiled, with a
        /// zone open for it or not.
        #[test]
        fn r5347000_transformed_it_leaves_the_unit_exiled() {
            let (mut s, sorcerer) = sacked(false, json!([]), json!([POLYMORPH, FILLER]));
            let sack = sack(&s);
            s.play(POLYMORPH, json!({ "targets": pick::id(&sack.id) }));
            s.expect_in_zone(sorcerer.as_str(), "exile");
        }

        #[test]
        fn r1850003_a_sack_that_finds_no_zone_holds_nothing_and_the_unit_owed_to_that_side_is_exiled() {
            let mut s = crate::scenario(json!({
                "seed": "sack-none",
                "p1": { "hand": [SORCERER, FILLER], "library": crate::filler(6), "mana": 10 },
                "p2": {
                    "hand": [FILLER],
                    "field": ([1, 2, 3, 4, 5].map(|lane| json!({ "def": VANILLA, "lane": lane }))),
                    "backrow": [{ "def": SACKED, "radiant": true, "lane": 1 }],
                    "library": crate::filler(6),
                },
            }));
            let sorcerer = s.card(SORCERER).id.clone();
            s.play(SORCERER, json!({ "zone": 2, "targets": [{ "pick": "hero", "player": "p2" }] }));
            assert!((1..=5).filter_map(|lane| s.unit(P2, lane)).all(|card| card.def_id != ID));
            assert!(s.state().held.iter().flatten().next().is_none());
            s.expect_in_zone(sorcerer.as_str(), "exile");
        }

        #[test]
        fn a_sack_holding_nothing_summons_nothing() {
            let mut s = crate::scenario(json!({
                "p1": { "hand": [HIT_JOB, FILLER], "library": crate::filler(4), "mana": 10 },
                "p2": { "field": [{ "def": ID, "lane": 3 }], "library": crate::filler(4) },
            }));
            let sack = s.unit_at(P2, 3).id;
            s.play(HIT_JOB, json!({ "targets": pick::id(&sack) }));
            assert!((1..=5).all(|lane| s.unit(P2, lane).is_none()));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r638_a_radiant_sack_is_0_8_and_crumbles_at_its_brittle_1_releasing_the_unit() {
            let (mut s, sorcerer) = sacked(false, json!([{ "def": ID, "radiant": true, "lane": 5 }]), json!([FILLER]));
            let radiant = s.unit_at(P1, 5);
            s.expect_stats(&radiant, json!({ "attack": 0, "health": 8 }));
            let held = s.state_mut().held.as_mut().expect("the Sorcerer held");
            held[0].holder_id = radiant.id.clone();
            let mut turns = 0;
            // A token ceases to exist as it leaves the field (R11).
            while s.unit(P1, 5).is_some_and(|card| card.id == radiant.id) {
                crate::next_turn_of(&mut s, P1);
                turns += 1;
                assert!(turns <= 2, "Brittle 1 crumbles it within a cycle");
            }
            assert!(matches!(s.card(sorcerer.as_str()).zone, Zone::Field { player: P1, row: Row::Units, .. }));
        }

        /// R4817000, §5.2: a base Sack made Radiant where it stands (C+ #65.4 Golden Grape) starts the
        /// Brittle 1 its Radiant face newly prints, so it crumbles a turn cycle later, as one that
        /// entered the field Radiant does.
        #[test]
        fn r4817000_a_base_sack_made_radiant_where_it_stands_starts_brittle_1_and_crumbles() {
            const GRAPE: &str = "classicplus-065-4"; // Golden Grape: "Make a card … Radiant."
            let board = |radiant: bool| {
                crate::scenario(json!({
                    "seed": "sack",
                    "p1": { "hand": [GRAPE, FILLER], "field": [{ "def": ID, "radiant": radiant }],
                            "library": crate::filler(5), "mana": 10 },
                    "p2": { "hand": [FILLER], "library": crate::filler(5) },
                }))
            };
            let cycle = |s: &mut Scenario| {
                s.end_turn(); // p1's turn ends, p2's starts
                s.end_turn(); // p2's ends, p1's starts: the first tick of a count started two turns before
            };

            let mut control = board(true);
            assert!(control.card(ID).brittle.is_some(), "control: its printed Brittle started");
            cycle(&mut control);
            assert!(control.unit(P1, 1).is_none(), "control: a Sack that entered Radiant crumbles");

            let mut s = board(false);
            let id = s.card(ID).id.clone();
            assert_eq!(s.card(id.as_str()).brittle, None);
            let targets = pick::card(&s, id.as_str());
            s.play(GRAPE, json!({ "targets": targets }));
            assert!(s.card(id.as_str()).radiant, "Golden Grape made it Radiant");
            assert!(s.stats(id.as_str()).keywords.contains(&Keyword::Brittle { n: 1 }));
            assert_eq!(s.card(id.as_str()).brittle.map(|brittle| brittle.count), Some(1));
            cycle(&mut s);
            assert!(
                s.unit(P1, 1).is_none(),
                "its Brittle 1 crumbles it a turn cycle later (its count: {:?})",
                s.unit(P1, 1).and_then(|card| card.brittle)
            );
        }
    }
}
