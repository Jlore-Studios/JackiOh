//! SPEC §8.16 VG #23 Bonesaw (R5865906, R2476000, R8686001).
//! A Field Spell, Item and Power-Item, 3/6 (Radiant 6/12), with Animated
//! on your turn and Pierce. Its play is Sorrow Blade's Choose one (R5865905): as itself it gains First Strike
//! and Rush (Radiant also Frenzy); or it Equips a friendly Unit, which becomes a Field Spell with Animated on
//! your turn. After this attacks it gains +`gain` Attack (Radiant +4) for good and counts the attack; at the
//! third it is given Ignores Taunt (R5865963's mark). Equipped, the host carries both and counts its own.

use jackioh_engine::combat::IGNORES_TAUNT_KEY;
use jackioh_engine::effects::{RememberOntoArgs, remember, remember_onto};
use jackioh_engine::prelude::*;

use crate::scripts::vainglorious::c022_sorrow_blade::choose_one;

pub const ID: &str = "vainglorious-023";

const ATTACKS: &str = "attacks";
/// "The third time".
const IGNORES_TAUNT_AT: i64 = 3;

/// R8686001, R2476000: on the field, the attacks it has counted toward "The third time" (R78 forgets them off the
/// field). Each attack was public.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let counted = ctx.self_.memory.get(ATTACKS).and_then(Value::as_i64).unwrap_or(0) as i32;
        vec![count_preview("The third time", counted)]
    })
}

fn saw(radiant: bool, keywords: &'static [&'static str]) -> Script {
    Script {
        after_attack: Some(hook(|ctx| {
            let attacks = recalled(ctx, ATTACKS).and_then(|value| value.as_i64()).unwrap_or(0) + 1;
            let mut effects = vec![
                buff(json_as(json!({ "target": { "of": "self" }, "attack": param(&*ctx, "gain") }))),
                remember(json_as(json!({ "key": ATTACKS, "value": attacks }))),
            ];
            if attacks == IGNORES_TAUNT_AT {
                effects.push(remember_onto(RememberOntoArgs {
                    target: TargetSpec::SelfCard,
                    key: IGNORES_TAUNT_KEY.to_string(),
                    value: json!(true),
                }));
            }
            effects
        })),
        preview: Some(preview()),
        ..choose_one(radiant, keywords)
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: saw(false, &["First Strike", "Rush"]),
        radiant: saw(true, &["First Strike", "Rush", "Frenzy"]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripts::vainglorious::c022_sorrow_blade::{EQUIP, STAND};
    use crate::testing::*;

    /// Always playable, so no turn ends by itself (§2.5).
    const SPELL: &str = "stand-in (1) Spell";
    const WALL: &str = "stand-in (1) 0/40 Taunt";
    const HERO: i32 = 30;

    fn sawing(radiant: bool) -> (Scenario, String) {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, SPELL], "library": filler(8), "mana": 10 },
            "p2": { "hand": [SPELL], "field": [WALL], "library": filler(8) },
        }));
        let saw = s.card(ID).id.clone();
        s.play(saw.as_str(), json!({ "modes": [STAND], "zone": 1 }));
        (s, saw)
    }

    /// One attack at the Taunt wall, then on to the controller's next turn.
    fn swing(s: &mut Scenario, saw: &str) {
        s.attack(saw, WALL);
        s.end_turn();
        s.end_turn();
    }

    mod base {
        use super::*;

        #[test]
        fn r5865906_each_attack_gives_it_2_attack_for_good() {
            let (mut s, saw) = sawing(false);
            for kind in [KeywordKind::Rush, KeywordKind::FirstStrike, KeywordKind::Pierce] {
                assert!(unit_has(s.state(), s.card(saw.as_str()), kind));
            }
            swing(&mut s, &saw);
            assert_eq!(s.stats(saw.as_str()).attack, 3 + 2);
            swing(&mut s, &saw);
            assert_eq!(s.stats(saw.as_str()).attack, 3 + 2 * 2);
            assert_eq!(s.card(saw.as_str()).memory.get(IGNORES_TAUNT_KEY), None);
            s.expect_refused(|s| s.attack(saw.as_str(), "hero"));
        }

        #[test]
        fn r5865906_equipped_its_host_carries_both_and_counts_its_own_attacks() {
            let mut s = scenario(json!({
                "p1": { "hand": [ID, SPELL], "field": ["stand-in (1) 2/2"], "library": filler(8), "mana": 10 },
                "p2": { "hand": [SPELL], "field": [WALL], "library": filler(8) },
            }));
            let saw = s.card(ID).id.clone();
            let host = s.unit_at(P1, 1).id;
            let picked = pick::id(&host);
            s.play(saw.as_str(), json!({ "modes": [EQUIP], "zone": 2, "targets": picked }));
            assert_eq!(face_type_of(s.state(), s.card(host.as_str())), CardType::FieldSpell);
            assert_eq!((s.stats(host.as_str()).attack, s.stats(host.as_str()).health), (2 + 3, 2 + 6));
            assert!(unit_has(s.state(), s.card(host.as_str()), KeywordKind::Pierce));
            for attacks in 1..=IGNORES_TAUNT_AT {
                assert_eq!(s.card(host.as_str()).memory.get(IGNORES_TAUNT_KEY), None, "before attack {attacks}");
                swing(&mut s, &host);
                assert_eq!(s.stats(host.as_str()).attack, 2 + 3 + 2 * attacks as i32);
            }
            assert_eq!(s.card(host.as_str()).memory.get(IGNORES_TAUNT_KEY), Some(&json!(true)));
            s.attack(host.as_str(), "hero");
            s.expect_health(P2, HERO - (2 + 3 + 2 * 3));
        }

        #[test]
        fn r5865906_after_its_third_attack_it_ignores_taunt() {
            let (mut s, saw) = sawing(false);
            for _ in 0..IGNORES_TAUNT_AT {
                swing(&mut s, &saw);
            }
            assert_eq!(s.card(saw.as_str()).memory.get(IGNORES_TAUNT_KEY), Some(&json!(true)));
            s.attack(saw.as_str(), "hero");
            s.expect_health(P2, HERO - (3 + 2 * 3));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865906_each_attack_gives_it_4_attack_and_it_has_frenzy() {
            let (mut s, saw) = sawing(true);
            assert!(unit_has(s.state(), s.card(saw.as_str()), KeywordKind::Frenzy));
            swing(&mut s, &saw);
            assert_eq!(s.stats(saw.as_str()).attack, 6 + 4);
        }

        #[test]
        fn r5865906_after_its_third_attack_it_ignores_taunt_with_first_strike_rush_and_pierce() {
            let (mut s, saw) = sawing(true);
            for kind in [KeywordKind::FirstStrike, KeywordKind::Rush, KeywordKind::Pierce] {
                assert!(unit_has(s.state(), s.card(saw.as_str()), kind));
            }
            for _ in 0..IGNORES_TAUNT_AT {
                swing(&mut s, &saw);
            }
            assert_eq!(s.card(saw.as_str()).memory.get(IGNORES_TAUNT_KEY), Some(&json!(true)));
            s.attack(saw.as_str(), "hero");
            s.expect_health(P2, HERO - (6 + 4 * 3));
        }

        #[test]
        fn r5865906_equipped_its_host_gains_the_radiant_stats_and_pierce() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": ID, "radiant": true }, SPELL], "field": ["stand-in (1) 2/2"], "library": filler(8), "mana": 10 },
                "p2": { "hand": [SPELL], "field": [WALL], "library": filler(8) },
            }));
            let saw = s.card(ID).id.clone();
            let host = s.unit_at(P1, 1).id;
            s.play(saw.as_str(), json!({ "modes": [EQUIP], "zone": 2, "targets": pick::id(&host) }));
            assert_eq!(face_type_of(s.state(), s.card(host.as_str())), CardType::FieldSpell);
            assert_eq!((s.stats(host.as_str()).attack, s.stats(host.as_str()).health), (2 + 6, 2 + 12));
            assert!(unit_has(s.state(), s.card(host.as_str()), KeywordKind::Pierce));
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
        fn r8686001_it_shows_the_attacks_counted_toward_the_third() {
            let mut s = board(json!({ "def": super::super::ID, "faceUp": true }));
            let id = s.card(super::super::ID).id.clone();
            assert_eq!(crate::preview_seen(&s, P1, &id), vec![("The third time".to_string(), 0, None)]);
            crate::remembering(&mut s, &id, super::super::ATTACKS, json!(2));
            assert_eq!(crate::preview_seen(&s, P2, &id), vec![("The third time".to_string(), 2, None)]);
        }
    }
}
