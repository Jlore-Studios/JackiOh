//! SPEC §8.16 VG #86 TmackTroggasaur (R5865100, R64, R5865604).
//! VG #85's trigger on the opponent's Spell (R5865604): it gains the declared `gain` Attack, then summons a
//! VG #85 (Radiant on Radiant) into its controller's leftmost open unit zone (R64); none open, none (R129).

use crate::scripts::vainglorious::c085_tmacktrogg::enemy_cast_a_spell;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-086";

const TROGG: &str = "vainglorious-085";

fn face(radiant: bool) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("tmacktroggasaur", &[GameEventType::CardPlayed], move |ctx, _event| {
                vec![
                    buff(json_as(json!({ "target": { "of": "self" }, "attack": param(&*ctx, "gain") }))),
                    summon(json_as(json!({ "defId": TROGG, "radiant": radiant }))),
                ]
            })
            .with_when(enemy_cast_a_spell),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, TROGG};
    use crate::testing::*;

    const SPELL: &str = "stand-in (0) Spell";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "field": [{ "def": ID, "radiant": radiant, "lane": 3 }], "hand": [FILLER], "library": filler(6) },
            "p2": { "hand": [SPELL, FILLER], "library": filler(6) },
        }))
    }

    fn check(radiant: bool, printed: i32, gain: i32) {
        let mut s = board(radiant);
        let saur = s.card(ID).id.clone();
        s.end_turn();
        s.play(SPELL, json!({}));
        assert_eq!(s.stats(&saur).attack, printed + gain);
        let trogg = s.unit(P1, 1).expect("R64: a TmackTrogg in the leftmost open zone");
        assert_eq!(trogg.def_id, TROGG);
        assert_eq!(trogg.radiant, radiant);
    }

    #[test]
    fn r5865604_base_an_enemy_spell_gives_it_4_attack_and_summons_a_tmacktrogg() {
        check(false, 4, 4);
    }

    #[test]
    fn r5865604_radiant_an_enemy_spell_gives_it_8_attack_and_summons_a_radiant_tmacktrogg() {
        check(true, 8, 8);
    }

    /// R5865604, R129: with no open unit zone (the GIGA fills lanes 3 and 4) it still gains its Attack and summons nothing.
    #[test]
    fn r5865604_with_no_open_zone_it_gains_and_summons_nothing() {
        for (radiant, printed, gain) in [(false, 4, 4), (true, 8, 8)] {
            let body = "stand-in (1) 1/1";
            let mut s = scenario(json!({
                "p1": {
                    "field": [
                        { "def": body, "lane": 1 },
                        { "def": body, "lane": 2 },
                        { "def": ID, "radiant": radiant, "lane": 3 },
                        { "def": body, "lane": 5 },
                    ],
                    "hand": [FILLER],
                    "library": filler(6),
                },
                "p2": { "hand": [SPELL, FILLER], "library": filler(6) },
            }));
            let saur = s.card(ID).id.clone();
            s.end_turn();
            s.play(SPELL, json!({}));
            assert_eq!(s.stats(&saur).attack, printed + gain, "radiant {radiant}");
            assert_eq!(s.last_count("summoned"), 0, "radiant {radiant}: no zone, no TmackTrogg");
            assert!(find_instance_by_def(&s, TROGG).is_none());
        }
    }

    fn find_instance_by_def(s: &Scenario, def_id: &str) -> Option<CardInstance> {
        (1..=5).filter_map(|lane| s.unit(P1, lane)).find(|card| card.def_id == def_id)
    }
}
