//! S #135 Sacked (SPEC §8.10 row 135; R17, R427, R1850003, R1875004).
//! Answers §10.5 cardResolved of an opponent's played Unit (R427, R1875004, Core #41; R61, R174).
//! Summons Sack (S #135.1, R1850003, R64); holds the Unit beneath via hold_beneath (R78, R11), `at_death`
//! (R5347000). `script_kept_5347` keeps the older hold, let go however the Sack left (R1875005, R767000).

use jackioh_engine::effects::hold_beneath;
use jackioh_engine::prelude::*;
use jackioh_engine::query::left_field_since_resolved;

pub const ID: &str = "stinkyscape-135";

const SACK: &str = "stinkyscape-135-1";

fn answers(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::CardResolved { player, permanent, .. } = event else {
        return false;
    };
    // R2179002: a card cast on draw is no play. R783005: a Unit set by its Cloaked is the Trap it was set as.
    *player != ctx.controller
        && !cast_on_draw_event(event)
        && played_type_of(&*ctx.state, event) == Some(CardType::Unit)
        && (*permanent || !left_field_since_resolved(&*ctx.state, event))
}

/// R1875004: "they control" is the Sack summoned for the opponent, "you control" for the Trap's. The Unit
/// returns at the Sack's Death alone when `at_death` (R5347000).
fn sacked(sack_for: &'static str, at_death: bool) -> Script {
    let stuff = TriggerDef::new("sacked", &[GameEventType::CardResolved], move |_ctx, event| {
        let GameEvent::CardResolved {
            instance_id,
            permanent,
            ..
        } = event
        else {
            return Vec::new();
        };
        if !*permanent {
            return Vec::new();
        }
        let mut args = json!({
            "target": { "of": "instance", "instanceId": instance_id },
            "release": "holdersController",
            "holder": { "defId": SACK, "player": sack_for },
        });
        if at_death {
            args["atDeath"] = json!(true);
        }
        vec![hold_beneath(json_as(args))]
    })
    .with_when(|ctx, event| answers(ctx, event));
    Script {
        triggers: vec![stuff],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: sacked("enemy", true),
        radiant: sacked("self", true),
    }
}

/// R767000, R1875005: replays before #5347, where the hold let go however the Sack left.
pub fn script_kept_5347() -> CardScripts {
    CardScripts {
        base: sacked("enemy", false),
        radiant: sacked("self", false),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::{ID, SACK};

    const FILLER: &str = "core-005"; // Stockpile: a Spell, so no turn ends by itself
    const RUSH_TOKEN: &str = "core-t-rush"; // Rush Token: a unit token
    const BLOCKER: &str = "stand-in (1) 4/4";
    const SORCERER: &str = "core-068"; // Twisted Sorcerer
    const LAR: &str = "classicplus-076"; // Brother Lar
    const HIT_JOB: &str = "core-016"; // Hit Job
    const ZAP: &str = "core-036"; // Magic Jammed: a Spell, leaves the trap set

    fn trapped(radiant: bool, hand: Value) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "sacked",
            "p1": { "hand": hand, "library": crate::filler(6), "mana": 10 },
            "p2": {
                "hand": [HIT_JOB, FILLER],
                "backrow": [{ "def": ID, "radiant": radiant, "lane": 1 }],
                "library": crate::filler(6),
            },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn sack_of(s: &Scenario, player: PlayerId) -> Option<CardInstance> {
        (1..=5).filter_map(|lane| s.unit(player, lane)).find(|card| card.def_id == SACK)
    }

    fn held_ids(s: &Scenario) -> Vec<String> {
        s.state()
            .held
            .iter()
            .flatten()
            .map(|held| held.card.id.clone())
            .collect()
    }

    mod base {
        use super::*;

        /// R64's leftmost open zone, the one the Unit left counted among them.
        #[test]
        fn r64_the_zone_the_unit_left_counts_as_open() {
            let mut s = crate::scenario(json!({
                "seed": "sacked-zone",
                "p1": {
                    "hand": [SORCERER, FILLER],
                    "field": [{ "def": BLOCKER, "lane": 1 }],
                    "library": crate::filler(6),
                    "mana": 10,
                },
                "p2": {
                    "hand": [HIT_JOB, FILLER],
                    "backrow": [{ "def": ID, "lane": 1 }],
                    "library": crate::filler(6),
                },
            }));
            s.play(SORCERER, json!({ "zone": 2, "targets": [{ "pick": "hero", "player": "p2" }] }));
            let sack = s.unit(P1, 2).expect("a Unit in lane 2");
            assert_eq!(sack.def_id, SACK);
        }

        #[test]
        fn r11_a_unit_token_stuffed_in_ceases_to_exist() {
            let mut s = trapped(false, json!([RUSH_TOKEN, FILLER]));
            s.play(RUSH_TOKEN, json!({ "zone": 3 }));
            assert!(sack_of(&s, P1).is_some(), "the Sack is summoned");
            assert!(held_ids(&s).is_empty(), "nothing waits beneath it");
            let gone = |cards: &[CardInstance]| cards.iter().all(|card| card.def_id != RUSH_TOKEN);
            assert!(gone(&s.state().players[P1].graveyard), "no grave for a token");
            assert!(gone(&s.hand(P1)), "nor a hand");
        }

        #[test]
        fn r1875004_after_its_cry_the_unit_is_stuffed_into_a_sack_its_controller_controls() {
            let mut s = trapped(false, json!([SORCERER, FILLER]));
            let sorcerer = s.card(SORCERER).id.clone();
            s.play(SORCERER, json!({ "zone": 2, "targets": [{ "pick": "hero", "player": "p2" }] }));
            s.expect_health(P2, HERO_HEALTH - 4);
            assert_eq!(held_ids(&s), vec![sorcerer]);
            let sack = sack_of(&s, P1).expect("p1's Sack");
            s.expect_stats(&sack, json!({ "attack": 0, "health": 4 }));
            s.expect_in_zone(ID, "graveyard");
            let types: Vec<GameEventType> = s.last_events().iter().map(GameEvent::event_type).collect();
            let summoned = types.iter().rposition(|t| *t == GameEventType::Summoned);
            let held = types.iter().position(|t| *t == GameEventType::Held);
            assert!(summoned < held, "{types:?}");
        }

        /// R783005: a Unit set face-down by its Cloaked is a Trap play, no Unit played.
        #[test]
        fn r783005_a_unit_set_face_down_by_its_cloaked_leaves_sacked_set() {
            let mut s = trapped(false, json!([crate::CLOAKED_UNIT, FILLER]));
            crate::set_cloaked(&mut s, P1, crate::CLOAKED_UNIT, 1);
            assert!(held_ids(&s).is_empty());
            assert!(sack_of(&s, P1).is_none());
            s.expect_in_zone(ID, "field");
        }

        #[test]
        fn r1875004_no_death_fires_as_it_is_stuffed() {
            let mut s = trapped(false, json!([LAR, FILLER]));
            s.play(LAR, json!({ "zone": 1 }));
            let units: Vec<String> = (1..=5).filter_map(|lane| s.unit(P1, lane)).map(|card| card.def_id).collect();
            assert_eq!(units, vec![SACK.to_string()], "no Brother Ping");
        }

        #[test]
        fn r1875004_the_sacks_death_summons_it_for_its_controller_sick_and_with_no_cry() {
            let mut s = trapped(false, json!([SORCERER, FILLER]));
            let sorcerer = s.card(SORCERER).id.clone();
            s.play(SORCERER, json!({ "zone": 2, "targets": [{ "pick": "hero", "player": "p2" }] }));
            let sack = sack_of(&s, P1).expect("p1's Sack").id;
            s.end_turn();
            s.state_mut().players[P2].mana.current = 10;
            s.play(HIT_JOB, json!({ "targets": pick::id(&sack) }));
            let back = s.card(sorcerer.as_str()).clone();
            assert!(matches!(back.zone, Zone::Field { player: P1, row: Row::Units, .. }), "{:?}", back.zone);
            assert_eq!(back.summoned_turn, Some(s.state().turn), "summoning sick");
            s.expect_health(P2, HERO_HEALTH - 4);
        }

        #[test]
        fn r61_a_spell_or_its_own_sides_unit_leaves_it_set() {
            let mut s = trapped(false, json!([ZAP, FILLER]));
            s.play(ZAP, json!({ "targets": pick::id(&s.backrow(P2, 1).expect("set").id) }));
            assert!(!s.last_events().iter().any(|event| event.event_type() == GameEventType::TrapFired));
            let mut own = crate::scenario(json!({
                "p1": {
                    "hand": [LAR, FILLER],
                    "backrow": [{ "def": ID, "lane": 1 }],
                    "library": crate::filler(4),
                    "mana": 10,
                },
            }));
            own.play(LAR, json!({ "zone": 1 }));
            assert_eq!(own.backrow(P1, 1).map(|card| card.def_id), Some(ID.to_string()));
            assert!(sack_of(&own, P1).is_none());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1875004_the_sack_stands_on_its_casters_side_and_its_death_gives_the_unit_to_them() {
            let mut s = trapped(true, json!([SORCERER, FILLER]));
            let sorcerer = s.card(SORCERER).id.clone();
            s.play(SORCERER, json!({ "zone": 2, "targets": [{ "pick": "hero", "player": "p2" }] }));
            assert!(sack_of(&s, P1).is_none());
            let sack = sack_of(&s, P2).expect("p2's Sack");
            s.expect_stats(&sack, json!({ "attack": 0, "health": 4 }));
            s.end_turn();
            s.state_mut().players[P2].mana.current = 10;
            s.play(HIT_JOB, json!({ "targets": pick::id(&sack.id) }));
            let back = s.card(sorcerer.as_str()).clone();
            assert!(matches!(back.zone, Zone::Field { player: P2, row: Row::Units, .. }), "{:?}", back.zone);
            assert_eq!(back.controller, P2);
        }
    }
}
