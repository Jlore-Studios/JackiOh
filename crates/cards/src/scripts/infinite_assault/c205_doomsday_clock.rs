//! IA #205 Doomsday Clock (SPEC §8.13 row 205, R4577000, R4593005, R4992000, R1181000, R174, R169).
//! "In N turns" starts when the card arrives, played or summoned: its `Summoned` plants the
//! arrival controller's watched `delay` (R1181000) with a badge (R169) the view follows with the
//! countdown (R4992000), so it drops when the card leaves the field (R174).

use jackioh_engine::effects::{damage, delay};
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-205";

const STEP: &str = "doomsday";

fn arrived(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let Some(me) = ctx.live_self() else {
        return false;
    };
    matches!(event, GameEvent::Summoned { instance_id, .. } if *instance_id == me.id)
}

fn doomsday() -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("doomsday", &[GameEventType::Summoned], |ctx, _event| {
                let Some(me) = ctx.live_self() else {
                    return vec![];
                };
                let id = me.id.clone();
                let damage = param(&*ctx, "damage");
                let name = def_of(Some(&*ctx.state), ID).name.clone();
                vec![delay(json_as(json!({
                    "at": { "phase": "start", "player": "self" },
                    "step": STEP,
                    "turns": param(&*ctx, "turns"),
                    "label": format!("{name}: {damage} damage to the enemy hero"),
                    "watch": id,
                    "data": { "damage": damage },
                })))]
            })
            .with_when(arrived),
        ],
        delayed: Some(hook(|ctx| {
            let damage_amount = ctx.data.get("damage").and_then(Value::as_i64).unwrap_or(0) as i32;
            vec![damage(json_as(json!({
                "to": { "of": "enemyHero" },
                "amount": damage_amount,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // The same script: the Radiant face's 20, in its badge too, is its declared `damage`.
    let radiant = doomsday();
    CardScripts {
        base: doomsday(),
        radiant,
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{next_turn_of, scenario};

    const FILLER: &str = "core-005"; // Stockpile: a play always open, so no turn ends by itself.
    const HIT_JOB: &str = "core-016"; // Hit Job: Destroy a Unit.

    fn dealt(radiant: bool, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, HIT_JOB, FILLER],
                "library": crate::filler(6),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(8) },
        }))
    }

    fn played(radiant: bool, seed: &str) -> Scenario {
        let mut s = dealt(radiant, seed);
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    fn badges(s: &Scenario, viewer: PlayerId) -> Vec<String> {
        let view = s.view(viewer);
        let seat = if viewer == P1 { view.you } else { view.opponent };
        seat.modifiers
            .into_iter()
            .map(|modifier| modifier.label)
            .filter(|label| label.starts_with("Doomsday Clock"))
            .collect()
    }

    fn assert_badge_counts_down_once(s: &mut Scenario, damage: i32) {
        for viewer in [P1, P2] {
            assert_eq!(
                badges(s, viewer),
                vec![format!("Doomsday Clock: {damage} damage to the enemy hero in 4 turns")],
                "{viewer:?} reads the damage and the countdown once"
            );
        }
        next_turn_of(s, P1);
        for viewer in [P1, P2] {
            let shown = badges(s, viewer);
            assert_eq!(
                shown,
                vec![format!("Doomsday Clock: {damage} damage to the enemy hero in 3 turns")],
                "{viewer:?} reads the next turn's countdown once"
            );
            assert!(shown.iter().all(|label| !label.contains("turns in")), "no doubled count");
        }
    }

    fn hero(s: &Scenario) -> i32 {
        s.state().players[P2].hero.health
    }

    mod base {
        use super::*;

        #[test]
        fn r4593005_deals_10_at_the_4th_own_start_and_nothing_before() {
            let mut s = played(false, "doomsday-base");
            for _ in 0..3 {
                next_turn_of(&mut s, P1);
                assert_eq!(hero(&s), HERO_HEALTH, "the first three starts are quiet");
            }
            next_turn_of(&mut s, P1);
            assert_eq!(hero(&s), HERO_HEALTH - 10);
        }

        #[test]
        fn r4992000_the_badge_says_10_damage_and_counts_down_once() {
            let mut s = played(false, "doomsday-badge");
            assert_badge_counts_down_once(&mut s, 10);
        }

        #[test]
        fn r4992000_a_buff_to_damage_changes_the_badge_and_the_hit() {
            let mut s = dealt(false, "doomsday-buff");
            s.card_mut(ID).tuning = Some(json_as(json!({ "numbers": { "damage": 1 } })));
            s.play(ID, json!({ "zone": 1 }));
            assert_badge_counts_down_once(&mut s, 12);
            for _ in 0..3 {
                next_turn_of(&mut s, P1);
            }
            assert_eq!(hero(&s), HERO_HEALTH - 12);
        }

        #[test]
        fn r4593005_nothing_fires_once_it_leaves_the_field() {
            let mut s = played(false, "doomsday-gone");
            let unit = s.unit_at(P1, 1);
            s.play(HIT_JOB, pick::targets(pick::instance(&unit)));
            for _ in 0..5 {
                next_turn_of(&mut s, P1);
            }
            assert_eq!(hero(&s), HERO_HEALTH);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4593005_deals_20_at_the_4th_own_start() {
            let mut s = played(true, "doomsday-radiant");
            for _ in 0..3 {
                next_turn_of(&mut s, P1);
            }
            next_turn_of(&mut s, P1);
            assert_eq!(hero(&s), HERO_HEALTH - 20);
        }

        #[test]
        fn r4992000_the_badge_says_20_damage_on_the_radiant_face() {
            let mut s = played(true, "doomsday-badge-radiant");
            assert_badge_counts_down_once(&mut s, 20);
        }
    }
}
