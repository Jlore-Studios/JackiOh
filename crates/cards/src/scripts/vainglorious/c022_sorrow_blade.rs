//! SPEC §8.16 VG #22 Sorrow Blade (R5865905). A Field Spell Power-Item, 9/3 (Radiant 18/6), Animated on your
//! turn, animating as it enters on its controller's turn (R383). Choose one (R81): `stand`, First Strike and
//! Rush (Radiant also Frenzy) for good; or `equip`, fused into a declared other Unit (R77, R1086), which
//! becomes a Field Spell Animated on your turn (R5865216); an Immutable Unit is no host (R5865908).

use jackioh_engine::effects::{chosen_options, fuse_cards};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-022";

pub const STAND: &str = "stand";
pub const EQUIP: &str = "equip";
const WEAPON_HOST: &str = "weaponHost";

fn host(ctx: &EffectContext<'_>) -> Option<String> {
    ctx.targets.iter().find_map(|selection| match selection {
        Selection::Instance { instance_id } => Some(instance_id.clone()),
        _ => None,
    })
}

/// The "Choose one" play a weapon Item shares (#22 Sorrow Blade, #23 Bonesaw).
pub fn choose_one(radiant: bool, keywords: &'static [&'static str]) -> Script {
    Script {
        modes: vec![ModeDecl { kind: PromptKind::Mode, options: vec![STAND.to_string(), EQUIP.to_string()] }],
        targets: vec![TargetDecl::target(
            0,
            1,
            json!({ "side": "ally", "of": ["unit"], "excludeSelf": true, "check": WEAPON_HOST }),
        )],
        target_checks: IndexMap::from([(
            WEAPON_HOST,
            target_check(|args| args.candidate.is_some_and(|unit| !is_immutable(args.state, unit))),
        )]),
        cry: Some(hook(move |ctx| {
            let mode = chosen_options(ctx).into_iter().next();
            let Some(me) = ctx.self_.as_ref().map(|card| card.id.clone()) else {
                return vec![];
            };
            match mode.as_deref() {
                Some(EQUIP) => {
                    let Some(host) = host(ctx) else {
                        return vec![];
                    };
                    if find_instance(ctx.state, &host).is_some_and(|unit| is_immutable(ctx.state, unit)) {
                        return vec![];
                    }
                    vec![
                        fuse_cards(json_as(json!({
                            "instanceIds": [me],
                            "targetInstanceId": host,
                            "radiantIngredients": radiant,
                        }))),
                        become_animated_field_spell(json_as(json!({ "of": "instance", "instanceId": host }))),
                    ]
                }
                Some(STAND) => keywords
                    .iter()
                    .map(|kind| grant_keyword(json_as(json!({ "target": { "of": "self" }, "keyword": { "kind": kind } }))))
                    .collect(),
                _ => vec![],
            }
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: choose_one(false, &["First Strike", "Rush"]),
        radiant: choose_one(true, &["First Strike", "Rush", "Frenzy"]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SPELL: &str = "stand-in (1) Spell";
    const HOST: &str = "stand-in (1) 2/2";

    fn armed(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, SPELL],
                "field": [HOST],
                "library": filler(6),
                "mana": 10,
            },
            "p2": { "hand": [SPELL], "library": filler(6) },
        }))
    }

    fn has(s: &Scenario, id: &str, kind: KeywordKind) -> bool {
        unit_has(s.state(), s.card(id), kind)
    }

    mod base {
        use super::*;

        #[test]
        fn r5865905_as_itself_it_stands_animated_with_first_strike_and_rush() {
            let mut s = armed(false);
            let blade = s.card(ID).id.clone();
            s.play(blade.as_str(), json!({ "modes": [STAND], "zone": 2 }));
            assert!(is_animated(s.state(), s.card(blade.as_str())));
            assert!(has(&s, &blade, KeywordKind::FirstStrike));
            assert!(has(&s, &blade, KeywordKind::Rush));
            assert!(!has(&s, &blade, KeywordKind::Frenzy));
            assert_eq!(s.stats(blade.as_str()).attack, 7);
        }

        #[test]
        fn r5865905_equipped_its_host_gains_its_stats_and_becomes_a_field_spell() {
            let mut s = armed(false);
            let blade = s.card(ID).id.clone();
            let host = s.unit_at(P1, 1);
            s.play(blade.as_str(), json!({ "modes": [EQUIP], "zone": 2, "targets": pick::instance(&host) }));
            let live = s.card(host.id.as_str()).clone();
            assert_eq!(face_type_of(s.state(), &live), CardType::FieldSpell);
            assert_eq!(s.stats(host.id.as_str()).attack, 2 + 7);
            assert!(!has(&s, &host.id, KeywordKind::FirstStrike), "Equip gives no First Strike");
            s.end_turn();
            let live = s.card(host.id.as_str()).clone();
            assert!(matches!(live.zone, Zone::Field { row: Row::Backrow, .. }), "home at cleanup");
        }

        #[test]
        fn r5865905_the_host_gains_its_health_and_steps_out_on_its_next_turn() {
            let mut s = armed(false);
            let blade = s.card(ID).id.clone();
            let host = s.unit_at(P1, 1);
            s.play(blade.as_str(), json!({ "modes": [EQUIP], "zone": 2, "targets": pick::instance(&host) }));
            assert_eq!(s.stats(host.id.as_str()).health, 2 + 2);
            s.end_turn();
            let live = s.card(host.id.as_str()).clone();
            assert!(matches!(live.zone, Zone::Field { row: Row::Backrow, .. }), "off its turn in the backrow");
            s.end_turn();
            let live = s.card(host.id.as_str()).clone();
            assert!(matches!(live.zone, Zone::Field { row: Row::Units, .. }), "it steps out at its turn start");
            assert!(is_animated(s.state(), &live));
            assert_eq!(s.stats(host.id.as_str()).attack, 2 + 7);
            assert_eq!(s.stats(host.id.as_str()).health, 2 + 2);
        }
    }

    #[test]
    fn r5865908_an_immutable_unit_is_no_host_and_is_never_made_a_field_spell() {
        let mut s = scenario(json!({
            "p1": {
                "hand": [ID, SPELL],
                "field": ["stand-in (1) 2/2 Immutable"],
                "library": filler(6),
                "mana": 10,
            },
            "p2": { "hand": [SPELL], "library": filler(6) },
        }));
        let blade = s.card(ID).id.clone();
        let host = s.unit_at(P1, 1);
        s.expect_refused(|s| {
            s.play(blade.as_str(), json!({ "modes": [EQUIP], "zone": 2, "targets": pick::instance(&host) }))
        });
        let target = TargetSpec::Instance { instance_id: host.id.clone() };
        run_as(&mut s, become_animated_field_spell(target), P1);
        let live = s.card(host.id.as_str()).clone();
        assert_eq!(face_type_of(s.state(), &live), CardType::Unit);
        assert_eq!(live.granted_keywords, host.granted_keywords, "an Immutable Unit keeps its text");
        assert_eq!(live.became, None);
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865905_as_itself_it_also_gains_frenzy() {
            let mut s = armed(true);
            let blade = s.card(ID).id.clone();
            s.play(blade.as_str(), json!({ "modes": [STAND], "zone": 2 }));
            assert!(is_animated(s.state(), s.card(blade.as_str())));
            assert!(has(&s, &blade, KeywordKind::FirstStrike) && has(&s, &blade, KeywordKind::Rush));
            assert!(has(&s, &blade, KeywordKind::Frenzy));
            assert_eq!(s.stats(blade.as_str()).attack, 14);
        }

        #[test]
        fn r5865905_equipped_its_host_gains_the_radiant_stats() {
            let mut s = armed(true);
            let blade = s.card(ID).id.clone();
            let host = s.unit_at(P1, 1);
            s.play(blade.as_str(), json!({ "modes": [EQUIP], "zone": 2, "targets": pick::instance(&host) }));
            let live = s.card(host.id.as_str()).clone();
            assert_eq!(face_type_of(s.state(), &live), CardType::FieldSpell);
            assert_eq!(s.stats(host.id.as_str()).attack, 2 + 14);
            assert_eq!(s.stats(host.id.as_str()).health, 2 + 4);
            assert!(!has(&s, &host.id, KeywordKind::Frenzy), "Equip gives no Frenzy");
        }
    }
}
