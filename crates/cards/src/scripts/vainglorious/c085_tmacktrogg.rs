//! SPEC §8.16 VG #85 TmackTrogg (R5865100, R70, R2179002, R5865604).
//! A `cardPlayed` trigger on the opponent's Spell, a Cast included (R70) and a cast on draw not (R2179002),
//! as FvH #99's (R5865604): `buff` of the declared `gain` Attack on itself, a layer-4 buff (R78).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-085";

/// R5865604: the opponent cast a Spell.
pub fn enemy_cast_a_spell(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    matches!(event, GameEvent::CardPlayed { player, .. } if *player != ctx.controller)
        && !cast_on_draw_event(event)
        && played_type_of(ctx.state, event) == Some(CardType::Spell)
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![
            TriggerDef::new("tmacktrogg", &[GameEventType::CardPlayed], |ctx, _event| {
                vec![buff(json_as(
                    json!({ "target": { "of": "self" }, "attack": param(&*ctx, "gain") }),
                ))]
            })
            .with_when(enemy_cast_a_spell),
        ],
        ..Script::default()
    };
    // The same script: the Radiant face's +8 is its declared `gain`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const SPELL: &str = "stand-in (0) Spell";
    const UNIT: &str = "stand-in (0) 1/1";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "field": [{ "def": ID, "radiant": radiant, "lane": 1 }],
                "hand": [SPELL, FILLER],
                "library": filler(6),
            },
            "p2": { "hand": [SPELL, SPELL, UNIT, FILLER], "library": filler(6) },
        }))
    }

    fn check(radiant: bool, printed: i32, gain: i32) {
        let mut s = board(radiant);
        let trogg = s.unit_at(P1, 1).id;
        s.play(SPELL, json!({}));
        assert_eq!(s.stats(&trogg).attack, printed, "its controller's own Spell");
        s.end_turn();
        s.play(UNIT, json!({}));
        assert_eq!(s.stats(&trogg).attack, printed, "a Unit is no Spell");
        s.play(SPELL, json!({}));
        s.play(SPELL, json!({}));
        assert_eq!(s.stats(&trogg).attack, printed + 2 * gain);
    }

    #[test]
    fn r5865604_base_each_enemy_spell_gives_it_4_attack() {
        check(false, 2, 4);
    }

    #[test]
    fn r5865604_radiant_each_enemy_spell_gives_it_8_attack() {
        check(true, 4, 8);
    }
}
