//! SPEC §8.16 VG #22 Sorrow Blade (R5865905). A Field Spell, Item and Power-Item, 9/3 (Radiant 18/6), with
//! Animated on your turn: played on its controller's turn it animates as it enters (R383) before its Cry.
//! Choose one (R81): `stand`, it gains First Strike and Rush (Radiant also Frenzy) for good; or `equip`,
//! with one declared other Unit of its controller's, it is fused into that Unit (R77, R1086's Equip: stats
//! summed, keywords and texts joined, the host kept) and the host becomes a Field Spell with Animated on
//! your turn (R5865216), going to a backrow zone at its controller's cleanup. `equip` with no host declared
//! does nothing more.

use jackioh_engine::effects::{chosen_options, fuse_cards};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-022";

pub const STAND: &str = "stand";
pub const EQUIP: &str = "equip";

fn host(ctx: &EffectContext<'_>) -> Option<String> {
    ctx.targets.iter().find_map(|selection| match selection {
        Selection::Instance { instance_id } => Some(instance_id.clone()),
        _ => None,
    })
}

/// The "Choose one" play a weapon Item shares (#22 Sorrow Blade, #23 Bonesaw).
pub fn choose_one(keywords: &'static [&'static str]) -> Script {
    Script {
        modes: vec![ModeDecl { kind: PromptKind::Mode, options: vec![STAND.to_string(), EQUIP.to_string()] }],
        targets: vec![TargetDecl::target(0, 1, json!({ "side": "ally", "of": ["unit"], "excludeSelf": true }))],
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
                    vec![
                        fuse_cards(json_as(json!({ "instanceIds": [me], "targetInstanceId": host }))),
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
        base: choose_one(&["First Strike", "Rush"]),
        radiant: choose_one(&["First Strike", "Rush", "Frenzy"]),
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
            assert_eq!(s.stats(blade.as_str()).attack, 9);
        }

        #[test]
        fn r5865905_equipped_its_host_gains_its_stats_and_becomes_a_field_spell() {
            let mut s = armed(false);
            let blade = s.card(ID).id.clone();
            let host = s.unit_at(P1, 1);
            s.play(blade.as_str(), json!({ "modes": [EQUIP], "zone": 2, "targets": pick::instance(&host) }));
            let live = s.card(host.id.as_str()).clone();
            assert_eq!(face_type_of(s.state(), &live), CardType::FieldSpell);
            assert_eq!(s.stats(host.id.as_str()).attack, 2 + 9);
            assert!(!has(&s, &host.id, KeywordKind::FirstStrike), "Equip gives no First Strike");
            s.end_turn();
            let live = s.card(host.id.as_str()).clone();
            assert!(matches!(live.zone, Zone::Field { row: Row::Backrow, .. }), "home at cleanup");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865905_as_itself_it_also_gains_frenzy() {
            let mut s = armed(true);
            let blade = s.card(ID).id.clone();
            s.play(blade.as_str(), json!({ "modes": [STAND], "zone": 2 }));
            assert!(has(&s, &blade, KeywordKind::Frenzy));
            assert_eq!(s.stats(blade.as_str()).attack, 18);
        }
    }
}
