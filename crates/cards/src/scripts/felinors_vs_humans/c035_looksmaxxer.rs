//! SPEC §8.14 FvH #35 Looksmaxxer (R8854001, R5235000, R1).
//! IA #16's read (R4577007) over every acting Unit, both sides and itself, through the layers
//! (`unit_view`): the highest shown Attack and, apart, the highest current Health; then `set_stats` on
//! itself, an overwrite (§6.3 Set stats, R2198000). Radiant: then `upgrade` of itself twice, one Buff drawn
//! at a time (R386, R1320), so they land on the copied line.

use jackioh_engine::prelude::*;

use crate::live_counts::{highest, in_hand};

pub const ID: &str = "felinorsvshumans-035";

const RADIANT_BUFFS: i32 = 2;

fn best_looks(ctx: &EffectContext<'_>) -> Option<(i32, i32)> {
    let views: Vec<UnitView> = [ctx.controller, opponent_of(ctx.controller)]
        .into_iter()
        .flat_map(|player| active_units_of(ctx.state, player))
        .map(|unit| unit_view(ctx.state, unit))
        .collect();
    let attack = views.iter().map(|view| view.attack).max()?;
    let health = views.iter().map(|view| view.health).max()?;
    Some((attack, health))
}

fn looksmaxxer(buffs: i32) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = Vec::new();
            if let Some((attack, health)) = best_looks(ctx) {
                effects.push(set_stats(json_as(
                    json!({ "target": { "of": "self" }, "attack": attack, "health": health }),
                )));
            }
            if buffs > 0 {
                let buffs = param_or(&*ctx, "times", buffs);
                effects.push(upgrade(json_as(json!({ "target": { "of": "self" }, "times": buffs }))));
            }
            effects
        })),
        preview: Some(in_hand(|ctx| highest(ctx, &PLAYER_IDS, true))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: looksmaxxer(0),
        radiant: looksmaxxer(RADIANT_BUFFS),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    /// The highest Attack is on p1's side; p2's Unit is the healthiest, though wounded.
    const STRONG: &str = "stand-in (1) 7/2";
    const STURDY: &str = "stand-in (1) 1/12";

    /// p1 plays it into lane 3 beside a Strong, facing a Sturdy with `wound` damage: the Unit it became.
    fn played(radiant: bool, wound: i32) -> (Scenario, CardInstance) {
        played_beside(radiant, json!(STRONG), json!({ "def": STURDY, "damage": wound }))
    }

    /// As `played`, `strong` in p1's lane 1 and `sturdy` across.
    fn played_beside(radiant: bool, strong: Value, sturdy: Value) -> (Scenario, CardInstance) {
        let mut s = scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "field": [strong],
                "library": filler(4),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "field": [sturdy], "library": filler(4) },
        }));
        s.play(ID, json!({ "zone": 3 }));
        let looks = s.unit_at(P1, 3);
        (s, looks)
    }

    #[test]
    fn r8854001_declares_its_radiant_repeats() {
        crate::register_all();
        crate::declares(ID, &[("times", 2, 2)]);
    }

    /// The Strong's +3 Attack and the Sturdy's +2 Health, buffs over their printed lines, are what it reads.
    fn read_through_the_layers(radiant: bool) -> (Scenario, CardInstance) {
        let mut s = scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "field": [STRONG],
                "library": filler(4),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "field": [STURDY], "library": filler(4) },
        }));
        let (strong, sturdy) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
        s.card_mut(strong.as_str()).buffs.attack = 3;
        s.card_mut(sturdy.as_str()).buffs.health = 2;
        s.play(ID, json!({ "zone": 3 }));
        let looks = s.unit_at(P1, 3);
        (s, looks)
    }

    mod base {
        use super::*;

        #[test]
        fn the_highest_attack_and_health_are_read_through_the_layers() {
            let (mut s, looks) = read_through_the_layers(false);
            s.expect_stats(&looks, json!({ "attack": 7 + 3, "health": 12 + 2 }));
        }

        #[test]
        fn r4577007_it_takes_the_highest_attack_and_the_highest_health_among_units_of_both_sides() {
            let (mut s, looks) = played(false, 0);
            s.expect_stats(&looks, json!({ "attack": 7, "health": 12 }));
            assert_eq!(s.count("upgraded"), 0, "the base face Buffs nothing");
        }

        #[test]
        fn r4577007_the_highest_health_is_the_current_one_not_the_maximum() {
            let (mut s, looks) = played(false, 3);
            s.expect_stats(&looks, json!({ "attack": 7, "health": 9 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn the_highest_attack_and_health_are_read_through_the_layers_then_buffed() {
            let (s, looks) = read_through_the_layers(true);
            assert_eq!(s.count("upgraded"), 2);
            let view = s.stats(&looks);
            assert!(view.attack >= 7 + 3 && view.health >= 12 + 2, "{view:?}");
        }

        #[test]
        fn r386_it_copies_the_best_line_then_buffs_itself_twice() {
            let (s, looks) = played(true, 0);
            assert_eq!(s.count("upgraded"), 2, "two Buffs, one at a time");
            // A Buff draws a stat split or a keyword, never a loss: the copied line is the floor.
            let view = s.stats(&looks);
            assert!(view.attack >= 7 && view.health >= 12, "{view:?}");
        }
    }
}
