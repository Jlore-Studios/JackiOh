//! SPEC §8.16 VG #86 TmackTroggasaur (R5865100, R64, R5865604).
//! VG #85's trigger on the opponent's Spell (R5865604): `buff` of the declared `gain` Attack on itself, then
//! a `summon` of VG #85 into its controller's leftmost open unit zone (R64), Radiant on the Radiant face; no
//! zone open, none is summoned (R129). GIGA is catalog data.

use crate::scripts::vainglorious::c085_tmacktrogg::enemy_cast_a_spell;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-086";

/// VG #85 TmackTrogg.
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
}
