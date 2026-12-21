//! SPEC §8.16 VG #201 Learning to Spell (R5865100, R7758000, R7783007, R42, R1180001, R1859005, R384, R74, R2476000, R8686001).
//! Aura: a `destroyed` trigger counts each Unit, of either side, whose killer (R42) is a Spell its controller
//! controls, on the Field Spell's own memory (R78: a returned card starts again). Each `kills` (R386) counted
//! gain a `SpellDamage` +`spellDamage` player modifier that never expires (R1180001), so it outlasts the
//! Field Spell (R7783007). A Spell's "Destroy" names no killer (R42), so only its damage counts.
//! Activate (once a turn, R384): `add_random_from_catalog` of a damaging Spell (`dealsDamage`, R1859005);
//! Radiant, made Radiant (R74).

use jackioh_engine::effects::{RememberArgs, add_random_from_catalog, remember};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-201";

/// The memory key of the kills counted toward the next gain.
const KILLS: &str = "spellKills";
/// "Gain Spell Damage +1".
const SPELL_DAMAGE: i32 = 1;

/// R7783007: whether `event` is the death of a Unit whose killer is a Spell `player` controls.
fn killed_by_own_spell(state: &GameState, event: &GameEvent, player: PlayerId) -> bool {
    let GameEvent::Destroyed {
        killer_id: Some(killer_id),
        ..
    } = event
    else {
        return false;
    };
    is_unit_death(state, event)
        && find_instance(state, killer_id).is_some_and(|killer| {
            killer.controller == player && def_of(Some(state), &killer.def_id).type_ == CardType::Spell
        })
}

fn count() -> TriggerDef {
    TriggerDef::new("vg-201-spell-kills", &[GameEventType::Destroyed], |ctx, _event| {
        let kills = recalled(ctx, KILLS).and_then(|value| value.as_i64()).unwrap_or(0) + 1;
        let needed = i64::from(param(&*ctx, "kills").max(1));
        let mut effects = vec![remember(RememberArgs {
            key: KILLS.to_string(),
            value: json!(kills % needed),
        })];
        if kills >= needed {
            let amount = param_or(&*ctx, "spellDamage", SPELL_DAMAGE);
            effects.push(add_player_modifier(json_as(json!({
                "mod": { "expiry": { "until": "never" }, "kind": "spellDamage", "amount": amount },
            }))));
        }
        effects
    })
    .with_when(|ctx, event| killed_by_own_spell(&*ctx.state, event, ctx.controller))
}

/// R8686001, R2476000: on the field, the kills counted toward its next gain, after "Each time your Spells have destroyed
/// {kills} more Units" (R78 forgets them off the field). Each death was public.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let counted = ctx.self_.memory.get(KILLS).and_then(Value::as_i64).unwrap_or(0) as i32;
        vec![count_preview(&format!("Each time your Spells have destroyed {} more Units", param(&ctx, "kills")), counted)]
    })
}

fn face(radiant: bool) -> Script {
    Script {
        triggers: vec![count()],
        preview: Some(preview()),
        activations: vec![ActivationDecl {
            id: "spell".to_string(),
            label: "Add a random damaging Spell to your hand".to_string(),
            uses: ActivationUses::Count(1),
            cost: None,
            targets: Vec::new(),
            modes: Vec::new(),
            can_activate: None,
            has: None,
            run: hook(move |_ctx| {
                vec![add_random_from_catalog(json_as(json!({
                    "query": { "type": "Spell", "dealsDamage": true },
                    "radiant": radiant,
                })))]
            }),
        }],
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
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::damage::spell_damage_of;

    /// Classic+ #21: (0), damage to every Unit.
    const SWEEP: &str = "classicplus-021";
    /// Dies to a sweep.
    const FRAIL: &str = "stand-in (1) 1/1";

    /// `frail` 1/1s on p2's side and `own` on p1's, p1 holding `sweeps` sweeps.
    fn board_with(radiant: bool, frail: usize, own: usize, sweeps: usize) -> Scenario {
        let hand: Vec<Value> = (0..sweeps).map(|_| json!(SWEEP)).chain([json!(FILLER)]).collect();
        let row = |count: usize| -> Vec<Value> { (0..count).map(|_| json!(FRAIL)).collect() };
        let mut s = scenario(json!({
            "seed": "vg-201",
            "p1": { "backrow": [card_spec(ID, radiant)], "field": row(own), "hand": hand, "library": filler(4), "mana": 10 },
            "p2": { "field": row(frail), "hand": [FILLER], "library": filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn board(radiant: bool, frail: usize, sweeps: usize) -> Scenario {
        board_with(radiant, frail, 0, sweeps)
    }

    fn activated(radiant: bool) -> Vec<CardInstance> {
        let mut s = board(radiant, 0, 0);
        s.activate(ID, json!({}));
        s.hand(P1).into_iter().skip(1).collect()
    }

    #[test]
    fn r7783007_combat_kills_count_nothing() {
        let mut s = scenario(json!({
            "seed": "vg-201-combat",
            "p1": { "backrow": [ID], "field": ["stand-in (1) 9/9", "stand-in (1) 9/9", "stand-in (1) 9/9"], "hand": [FILLER], "library": filler(4) },
            "p2": { "field": [FRAIL, FRAIL, FRAIL], "hand": [FILLER], "library": filler(4) },
        }));
        for lane in 1..=3 {
            let (own, enemy) = (s.unit_at(P1, lane), s.unit_at(P2, lane));
            s.attack(&own, &enemy);
        }
        assert_eq!(spell_damage_of(s.state(), P1), 0);
    }

    mod base {
        use super::*;

        #[test]
        fn r7783007_three_spell_kills_gain_spell_damage_1_for_good() {
            let mut s = board(false, 2, 1);
            s.play(SWEEP, json!({}));
            assert_eq!(spell_damage_of(s.state(), P1), 0, "two of three");
            let mut s = board(false, 3, 1);
            s.play(SWEEP, json!({}));
            assert_eq!(spell_damage_of(s.state(), P1), 1);
            s.end_turn();
            s.end_turn();
            assert_eq!(spell_damage_of(s.state(), P1), 1, "for the rest of the game");
        }

        #[test]
        fn r7783007_six_spell_kills_on_either_side_gain_2() {
            let mut s = board(false, 5, 1);
            s.play(SWEEP, json!({}));
            assert_eq!(spell_damage_of(s.state(), P1), 1, "five: one gain, two toward the next");
            let mut s = board_with(false, 3, 3, 1);
            s.play(SWEEP, json!({}));
            assert_eq!(spell_damage_of(s.state(), P1), 2, "its controller's own Units count too");
        }

        #[test]
        fn r1859005_its_activate_adds_a_damaging_spell() {
            let added = activated(false);
            assert_eq!(added.len(), 1);
            let def = card_def(&added[0].def_id);
            assert_eq!((def.type_, def.deals_damage), (CardType::Spell, Some(true)), "{}", def.id);
            assert!(!added[0].radiant);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7783007_two_spell_kills_gain_spell_damage_1() {
            let mut s = board(true, 2, 1);
            s.play(SWEEP, json!({}));
            assert_eq!(spell_damage_of(s.state(), P1), 1);
        }

        #[test]
        fn r1859005_its_activate_adds_a_radiant_damaging_spell() {
            let added = activated(true);
            assert_eq!(added.len(), 1);
            assert_eq!(card_def(&added[0].def_id).deals_damage, Some(true));
            assert!(added[0].radiant);
        }
    }

    /// R8686001 (R2476000): what the card remembers, shown in its text.
    mod r8686001_shows_what_it_remembers {
        use super::*;
        fn board(def: Value) -> Scenario {
            scenario(json!({
                "seed": "remembered",
                "p1": { "backrow": [def], "hand": [FILLER, FILLER], "library": crate::filler(4), "mana": 10 },
                "p2": idle(),
            }))
        }

        #[test]
        fn r8686001_it_shows_the_kills_counted_toward_its_next_gain() {
            let mut s = board(json!({ "def": super::super::ID, "faceUp": true }));
            let id = s.card(super::super::ID).id.clone();
            let seen = crate::preview_seen(&s, P1, &id);
            assert_eq!(seen.len(), 1);
            assert!(seen[0].0.starts_with("Each time your Spells have destroyed ") && seen[0].0.ends_with(" more Units"), "{seen:?}");
            assert_eq!(seen[0].1, 0);
            crate::remembering(&mut s, &id, super::super::KILLS, json!(2));
            assert_eq!(crate::preview_seen(&s, P2, &id), vec![(seen[0].0.clone(), 2, None)]);
        }
    }
}
