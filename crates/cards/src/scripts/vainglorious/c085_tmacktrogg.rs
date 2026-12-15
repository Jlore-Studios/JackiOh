//! SPEC §8.16 VG #85 TmackTrogg (R5865100, R70, R2179002, R5865604).
//! When the opponent plays a Spell, a Cast included (R70), not a cast on draw (R2179002), as FvH #99's
//! (R5865604): it gains the declared `gain` Attack (R78).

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

    /// VG #41 Flare Gun: its Activate Casts VG Flare (R70).
    const FLARE_GUN: &str = "vainglorious-041";
    const FIELD_SPELL: &str = "stand-in (0) Field Spell";
    const TRAP: &str = "stand-in (0) Trap";

    /// p2's turn, the TmackTrogg on p1's field and `p2` p2's side.
    fn enemy_turn(radiant: bool, p2: Value) -> (Scenario, String) {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": { "field": [{ "def": ID, "radiant": radiant, "lane": 1 }], "hand": [FILLER], "library": filler(6) },
            "p2": p2,
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let trogg = s.unit_at(P1, 1).id;
        (s, trogg)
    }

    /// R5865604, R70: a Spell the opponent Casts wakes it.
    #[test]
    fn r5865604_an_enemy_cast_wakes_it() {
        for (radiant, printed, gain) in [(false, 2, 4), (true, 4, 8)] {
            let (mut s, trogg) = enemy_turn(
                radiant,
                json!({ "hand": [FILLER], "backrow": [{ "def": FLARE_GUN, "faceUp": true }], "library": filler(6) }),
            );
            s.activate(FLARE_GUN, json!({ "ability": "flare" }));
            assert_eq!(s.stats(&trogg).attack, printed + gain, "radiant {radiant}");
        }
    }

    /// R5865604, R2179002: a Spell the opponent casts on draw does not.
    #[test]
    fn r5865604_an_enemy_cast_on_draw_does_not() {
        for (radiant, printed) in [(false, 2), (true, 4)] {
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": ID, "radiant": radiant, "lane": 1 }], "hand": [FILLER], "library": filler(6) },
                "p2": { "hand": [FILLER], "library": [SPELL, FILLER, FILLER] },
            }));
            for player in [P1, P2] {
                s.state_mut().players[player].auto_end_turn = Some(false);
            }
            let trogg = s.unit_at(P1, 1).id;
            let drawn = s.state().players[P2].library[0].id.clone();
            s.state_mut().players[P2].library[0].enchantments = Some(vec![jackioh_engine::wire::Enchantment::CastOnDraw]);
            s.end_turn();
            assert_eq!(s.state().active, P2);
            assert!(!s.hand(P2).iter().any(|card| card.id == drawn), "radiant {radiant}: it was cast as drawn");
            assert!(s.events().iter().any(|event| cast_on_draw_event(event)), "radiant {radiant}: a cast on draw");
            assert_eq!(s.stats(&trogg).attack, printed, "radiant {radiant}");
        }
    }

    /// R5865604: a Field Spell or a Trap the opponent plays is no Spell.
    #[test]
    fn r5865604_an_enemy_field_spell_or_trap_does_not() {
        for (radiant, printed) in [(false, 2), (true, 4)] {
            let (mut s, trogg) =
                enemy_turn(radiant, json!({ "hand": [FIELD_SPELL, TRAP, FILLER], "mana": 10, "library": filler(6) }));
            s.play(FIELD_SPELL, json!({}));
            s.play(TRAP, json!({}));
            assert_eq!(s.count("cardPlayed"), 2, "radiant {radiant}: both played");
            assert_eq!(s.stats(&trogg).attack, printed, "radiant {radiant}");
        }
    }
}
