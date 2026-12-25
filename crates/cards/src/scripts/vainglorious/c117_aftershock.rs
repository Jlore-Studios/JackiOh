//! SPEC §8.16 VG #117 Aftershock (R5865100, R7774006, R2199000, R1180001, R384).
//! After each of its controller's Units attacks (R2199000): a sourceless "Spell Damage +N this turn"
//! (R1180001), `spellDamage` 1 (Radiant 2), stacking. Activate once a turn (R384): one hit of `damage` on a
//! random standing enemy, hero included, and one more hit for each Spell Damage its controller has as it
//! resolves, each drawn anew; its source is a Field Spell, so no hit is raised by Spell Damage (R7774006).

use jackioh_engine::damage::spell_damage_of;
use jackioh_engine::effects::{DamageSplitArgs, damage_split};
use jackioh_engine::prelude::*;

use crate::live_counts::anywhere;

pub const ID: &str = "vainglorious-117";

const USES: i32 = 1;
/// "Deal 2 damage … 1 time": the hits before Spell Damage adds more.
const BASE_HITS: i32 = 1;

fn surge() -> Hook {
    hook(|ctx| {
        let turn = ctx.state.turn;
        let amount = param(&*ctx, "spellDamage");
        vec![add_player_modifier(json_as(json!({
            "mod": { "expiry": { "until": "thisTurn", "turn": turn }, "kind": "spellDamage", "amount": amount },
        })))]
    })
}

fn aftershock() -> Script {
    let quake = ActivationDecl {
        id: "quake".to_string(),
        label: "Deal {damage} damage to a random enemy, once and once more for each Spell Damage you have".to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(|ctx| {
            let per_hit = param(&*ctx, "damage");
            let hits = BASE_HITS + spell_damage_of(ctx.state, ctx.controller).max(0);
            vec![damage_split(DamageSplitArgs {
                amount: per_hit * hits,
                among: None,
                per_hit: Some(per_hit),
            })]
        }),
    };
    Script {
        ally_attack: Some(surge()),
        activations: vec![quake],
        preview: Some(anywhere(|ctx| {
            let raise = spell_damage_of(ctx.state, ctx.controller).max(0);
            [count_preview("per Spell Damage you have", raise)]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: aftershock(),
        radiant: aftershock(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::damage::spell_damage_of;

    const STRIKER: &str = "stand-in (1) 2/30";
    const WALL: &str = "stand-in (1) 0/60";

    fn shaken(radiant: bool, p2_field: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [FILLER],
                "field": [STRIKER, STRIKER],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "field": p2_field, "library": filler(6) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s
    }

    fn strike_twice(s: &mut Scenario) {
        let target = s.unit(P2, 1).map_or_else(|| "hero".to_string(), |wall| wall.id);
        for lane in 1..=2 {
            let striker = s.unit_at(P1, lane).id;
            s.attack(&striker, &target);
        }
    }

    fn hits(s: &Scenario) -> Vec<i32> {
        collect_events!(s.events(), GameEvent::Damage { source_id: Some(source), amount, .. } if source.as_str() == s.card(ID).id
            => *amount)
    }

    mod base {
        use super::*;

        #[test]
        fn r2199000_r1180001_each_friendly_attack_adds_spell_damage_1_this_turn() {
            let mut s = shaken(false, json!([WALL]));
            strike_twice(&mut s);
            assert_eq!(spell_damage_of(s.state(), P1), 2);
            s.end_turn();
            assert_eq!(spell_damage_of(s.state(), P1), 0, "gone at the cleanup");
        }

        #[test]
        fn r7774006_the_activate_hits_once_plus_once_per_spell_damage_each_hit_unraised() {
            let mut s = shaken(false, json!([]));
            strike_twice(&mut s);
            s.activate(ID, json!({ "ability": "quake" }));
            assert_eq!(hits(&s), vec![2, 2, 2], "1 + Spell Damage 2 hits of 2, none raised");
            assert_eq!(hero_of(s.state(), P2).health, starting_health_of(s.state(), P2) - 2 * 2 - 6);
        }

        #[test]
        fn r384_with_no_spell_damage_it_hits_once_and_only_once_a_turn() {
            let mut s = shaken(false, json!([]));
            s.activate(ID, json!({ "ability": "quake" }));
            assert_eq!(hits(&s), vec![2]);
            s.expect_refused(|s| s.activate(ID, json!({ "ability": "quake" })));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1180001_each_friendly_attack_adds_spell_damage_2_this_turn() {
            let mut s = shaken(true, json!([WALL]));
            strike_twice(&mut s);
            assert_eq!(spell_damage_of(s.state(), P1), 4);
            s.activate(ID, json!({ "ability": "quake" }));
            assert_eq!(hits(&s).len(), 5);
        }
    }
}
