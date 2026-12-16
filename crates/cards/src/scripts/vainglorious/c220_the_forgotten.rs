//! SPEC §8.16 VG #220 The Forgotten (R7778002, R5865010, R7760020, R7760021, R16).
//! Disenchant is catalog data; "Summon when Discarded" is Cast on Discard (R5865010). "When Disenchanted" is
//! a graveyard trigger on its own `disenchanted`. Its end of turn exiles the oldest card of its controller's
//! graveyard (§3: a graveyard is chronological). Its Death summons Core #40 Echoes of the Forgotten, the Field Spell
//! of that name, into its controller's leftmost open backrow zone (Radiant: Radiant).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-220";

const ECHOES: &str = "core-040"; // Echoes of the Forgotten

/// "When Disenchanted, your opponent discards 2 random cards" (Radiant: 4).
const DISCARDS: i32 = 2;
const RADIANT_DISCARDS: i32 = 4;

fn forgotten(radiant: bool) -> Script {
    let discards = if radiant { RADIANT_DISCARDS } else { DISCARDS };
    Script {
        static_flags: Some(StaticFlags {
            cast_on_discard: Some(true),
            ..StaticFlags::default()
        }),
        graveyard_triggers: vec![TriggerDef::new(
            "vg-220-disenchanted",
            &[GameEventType::Disenchanted],
            move |ctx, event| {
                let own = disenchanted_card(event)
                    .is_some_and(|(_, id)| ctx.self_.as_ref().is_some_and(|card| card.id == id));
                if !own {
                    return Vec::new();
                }
                vec![discard_random(json_as(json!({ "player": "enemy", "count": discards })))]
            },
        )],
        end_of_turn: Some(hook(|ctx| {
            let oldest = zone_cards(ctx.state, ctx.controller, OffFieldZone::Graveyard)
                .first()
                .map(|card| card.id.clone());
            oldest
                .map(|id| vec![exile(json_as(json!({ "target": { "of": "instance", "instanceId": id } })))])
                .unwrap_or_default()
        })),
        death: Some(hook(move |_ctx| {
            vec![summon(json_as(json!({ "defId": ECHOES, "radiant": radiant, "backrow": true })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: forgotten(false),
        radiant: forgotten(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ECHOES, ID};
    use crate::testing::*;

    /// VG #1 Cataclysm Black, a (0) Spell that discards your hand.
    const DUMP: &str = "vainglorious-001";
    const OLD: &str = "stand-in (0) Spell";

    fn hand_of(radiant: bool, extra: &[Value]) -> Scenario {
        let mut hand = vec![card_spec(ID, radiant)];
        hand.extend(extra.iter().cloned());
        scenario(json!({
            "p1": { "hand": hand, "library": filler(6), "mana": 10 },
            "p2": { "hand": [FILLER, FILLER, FILLER, FILLER, FILLER], "library": filler(6), "mana": 10 },
        }))
    }

    fn forgotten_on_field(s: &Scenario) -> CardInstance {
        s.unit_at(P1, 1)
    }

    mod base {
        use super::*;

        /// R7778002, R7760020: Disenchanted, it stays in the graveyard and the opponent discards 2 at random.
        #[test]
        fn r7778002_disenchanted_the_opponent_discards_two_at_random() {
            let mut s = hand_of(false, &[]);
            assert!(has_keyword(&s.stats(ID).keywords, KeywordKind::Disenchant), "Disenchant is printed");
            s.disenchant(ID);
            s.expect_in_zone(ID, "graveyard");
            assert_eq!(s.hand(P2).len(), 3);
            assert_eq!(s.pile(P2, "graveyard").len(), 2);
        }

        /// R7778002, R5865010: discarded, it is cast from the graveyard into its controller's leftmost open zone.
        #[test]
        fn r7778002_discarded_it_is_cast_onto_the_field() {
            let mut s = hand_of(false, &[json!(DUMP)]);
            s.play(DUMP, json!({}));
            s.expect_in_zone(ID, "field");
            assert_eq!(forgotten_on_field(&s).def_id, ID);
            assert_eq!(s.hand(P2).len(), 5, "a discard is no Disenchant (R7760021)");
        }

        /// R7778002: its controller's end of turn exiles the oldest card of their graveyard; the opponent's none.
        #[test]
        fn r7778002_its_end_of_turn_exiles_the_oldest_card_of_your_graveyard() {
            let mut s = scenario(json!({
                "p1": { "hand": [OLD, FILLER], "field": [ID], "library": filler(6), "graveyard": [OLD, FILLER] },
                "p2": { "hand": [FILLER], "library": filler(6) },
            }));
            let oldest = s.pile(P1, "graveyard")[0].id.clone();
            s.end_turn();
            s.expect_in_zone(oldest.as_str(), "exile");
            assert_eq!(s.pile(P1, "graveyard").len(), 1);
            s.end_turn();
            assert_eq!(s.pile(P1, "graveyard").len(), 1, "p2's end of turn exiles nothing");
        }

        /// R7778002: its Death summons Core #40 Echoes of the Forgotten into the leftmost open backrow zone.
        #[test]
        fn r7778002_its_death_summons_echoes_of_the_forgotten() {
            let mut s = scenario(json!({
                "p1": { "hand": [HIT_JOB, FILLER], "field": [ID], "library": filler(6), "mana": 10 },
                "p2": { "hand": [FILLER, FILLER], "library": filler(6) },
            }));
            let me = forgotten_on_field(&s).id;
            s.play(HIT_JOB, pick::targets(pick::id(&me)));
            let echo = s.backrow(P1, 1).expect("Echoes of the Forgotten");
            assert_eq!((echo.def_id.as_str(), echo.radiant), (ECHOES, false));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7778002_disenchanted_the_opponent_discards_four() {
            let mut s = hand_of(true, &[]);
            s.disenchant(ID);
            assert_eq!(s.hand(P2).len(), 1);
            assert_eq!(s.pile(P2, "graveyard").len(), 4);
        }

        #[test]
        fn r7778002_its_death_summons_a_radiant_echoes() {
            let mut s = scenario(json!({
                "p1": { "hand": [HIT_JOB, FILLER], "field": [card_spec(ID, true)], "library": filler(6), "mana": 10 },
                "p2": { "hand": [FILLER, FILLER], "library": filler(6) },
            }));
            let me = forgotten_on_field(&s).id;
            s.play(HIT_JOB, pick::targets(pick::id(&me)));
            let echo = s.backrow(P1, 1).expect("Echoes of the Forgotten");
            assert_eq!((echo.def_id.as_str(), echo.radiant), (ECHOES, true));
        }
    }
}
