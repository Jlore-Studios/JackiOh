//! SPEC §8.16 VG #8 Aegis (R5865100, R5865204, R5865909, R8972000, R767000).
//! A Field Spell. Its controller's Units (an aura) and hero (A6, R5865204) are Immune to Spells while it acts.
//! Radiant also Counters (§6.3) the first Spell the opponent plays each turn as it is announced.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-008";

fn immune_aura() -> AuraHook {
    aura_hook(|args: HookArgs<'_>| {
        vec![AuraEntry {
            applies: your_units(&args),
            mod_: StatMod {
                keywords: Some(vec![Keyword::ImmuneToSpells]),
                ..StatMod::default()
            },
        }]
    })
}

fn aegis(counters: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            hero_immune_to_spells: Some(true),
            ..StaticFlags::default()
        }),
        aura: Some(immune_aura()),
        triggers: if counters {
            vec![counter_first_enemy_spell()]
        } else {
            Vec::new()
        },
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: aegis(false),
        radiant: aegis(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::items::hero_immune_to_spells;

    /// Core #35 Lunar Eclipse: a Spell that deals 3 damage.
    const ECLIPSE: &str = LUNAR;
    const WALL: &str = "stand-in (1) 0/10";

    fn shielded(radiant: bool) -> Scenario {
        crate::scenario(json!({
            "active": "p2",
            "p1": {
                "hand": [FILLER],
                "field": [WALL],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(4),
            },
            "p2": { "hand": [ECLIPSE, ECLIPSE, FILLER], "mana": 10, "library": filler(4) },
        }))
    }

    fn countered(s: &Scenario) -> bool {
        s.last_events()
            .iter()
            .any(|event| matches!(event, GameEvent::Countered { .. }))
    }

    #[test]
    fn base_its_units_and_hero_are_immune_to_spells() {
        let mut s = shielded(false);
        let wall = s.unit_at(P1, 1);
        let immune = s
            .stats(&wall)
            .keywords
            .iter()
            .any(|keyword| matches!(keyword, Keyword::ImmuneToSpells));
        assert!(immune);
        assert!(hero_immune_to_spells(s.state(), P1));
        let at_wall = json!({ "targets": [{ "pick": "instance", "instanceId": wall.id }] });
        s.expect_refused(|s| s.play(ECLIPSE, at_wall.clone()));
        s.expect_refused(|s| {
            s.play(
                ECLIPSE,
                json!({ "targets": [{ "pick": "hero", "player": "p1" }] }),
            )
        });
        s.play(ECLIPSE, pick::targets(pick::hero("p2")));
        assert!(!countered(&s), "the base face counters nothing");
    }

    #[test]
    fn radiant_the_first_enemy_spell_each_turn_is_countered() {
        let mut s = shielded(true);
        assert!(hero_immune_to_spells(s.state(), P1));
        let wall = s.unit_at(P1, 1);
        assert!(has_keyword(&s.stats(&wall).keywords, KeywordKind::ImmuneToSpells));
        s.expect_refused(|s| s.play(ECLIPSE, json!({ "targets": pick::instance(&wall) })));
        s.play(ECLIPSE, pick::targets(pick::hero("p2")));
        assert!(countered(&s), "the first Spell is Countered");
        s.expect_health(P2, HERO_HEALTH);
        s.play(ECLIPSE, pick::targets(pick::hero("p2")));
        assert!(!countered(&s), "the second is not");
        s.expect_health(P2, HERO_HEALTH - 3);
    }

    /// The Radiant counter re-arms: the opponent's first Spell of their next turn is Countered again.
    #[test]
    fn radiant_the_counter_re_arms_each_turn() {
        let mut s = crate::scenario(json!({
            "active": "p2",
            "p1": {
                "hand": [FILLER],
                "backrow": [{ "def": ID, "radiant": true, "faceUp": true }],
                "library": filler(4),
            },
            "p2": { "hand": [ECLIPSE, ECLIPSE, ECLIPSE, FILLER], "mana": 10, "library": filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.play(ECLIPSE, pick::targets(pick::hero("p2")));
        assert!(countered(&s), "this turn's first");
        s.play(ECLIPSE, pick::targets(pick::hero("p2")));
        assert!(!countered(&s), "this turn's second");
        s.end_turn().end_turn();
        assert_eq!(s.state().active, P2);
        s.play(ECLIPSE, pick::targets(pick::hero("p2")));
        assert!(countered(&s), "the next turn's first is Countered again");
    }

    #[test]
    fn r5865909_buried_under_a_stack_its_aura_stops_and_a_spell_reaches_its_units() {
        // S #23 Warp Disruptor has Stack: played onto Aegis's backrow zone, it buries Aegis (R13).
        let disruptor = "stinkyscape-023";
        let mut s = crate::scenario(json!({
            "p1": {
                "hand": [disruptor, FILLER],
                "field": [WALL],
                "backrow": [{ "def": ID, "faceUp": true, "lane": 4 }],
                "mana": 10,
                "library": filler(4),
            },
            "p2": { "hand": [ECLIPSE, FILLER], "mana": 10, "library": filler(4) },
        }));
        let wall = s.unit_at(P1, 1);
        let immune = |s: &Scenario| s.stats(&wall).keywords.iter().any(|keyword| matches!(keyword, Keyword::ImmuneToSpells));
        assert!(immune(&s), "Aegis acts");
        s.play(disruptor, json!({ "zone": 4 }));
        assert_eq!(s.backrow(P1, 4).map(|card| card.def_id), Some(disruptor.to_string()), "Aegis is buried");
        assert!(!immune(&s), "a buried Aegis gives nothing");
        assert!(!hero_immune_to_spells(s.state(), P1));
        s.end_turn();
        s.play(ECLIPSE, json!({ "targets": pick::instance(&wall) }));
        s.expect_stats(&wall, json!({ "health": 10 - 3 }));
    }

    #[test]
    fn r8972000_magic_jammed_can_target_a_set_trap_beside_aegis() {
        const JAMMED: &str = "core-036";
        const TRAP: &str = "core-018";
        for radiant in [false, true] {
            let mut s = crate::scenario(json!({
                "active": "p2",
                "p1": { "hand": [FILLER], "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }, TRAP], "library": filler(4) },
                "p2": { "hand": [LUNAR, JAMMED, FILLER], "mana": 10, "library": filler(4) },
            }));
            if radiant {
                // Its Counter takes the first Spell of the turn.
                s.play(LUNAR, json!({ "targets": pick::hero(P2) }));
            }
            let trap = s.card(TRAP).clone();
            s.play(JAMMED, json!({ "targets": pick::instance(&trap) }));
            s.expect_in_zone(TRAP, "graveyard");
        }
    }
}
