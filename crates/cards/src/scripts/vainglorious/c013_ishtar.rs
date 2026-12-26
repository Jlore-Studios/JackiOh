//! SPEC §8.16 VG #13 Ishtar (R5865705, R53, R2396000, R64, R5865907).
//! Cry: `BLADES` Living Blades (#13.1) into R64's zones, a Flexible Blade taking the backrow when the unit row
//! is full. After it attacks, even gone (R2396000), each friendly Living Blade attacks its target in lane
//! order (R53), stopping once the target has left (R5865705). Fused into a Living Blade, it leads the others,
//! never itself, and only by its declared attack (R9157005).

use jackioh_engine::catalog::is_card;
use jackioh_engine::combat::{after_attack_of, hero_seat_of};
use jackioh_engine::effects::{
    ForcedAttackerFilter, ForcedAttacksArgs, ForcedSide, ForcedTarget, forced_attacks, summon,
};
use jackioh_engine::prelude::*;

use super::c013_1_living_blade::ID as BLADE;

pub const ID: &str = "vainglorious-013";

pub const BLADES: i32 = 4;

fn blades_follow() -> Hook {
    hook(|ctx| {
        let Some(facts) = after_attack_of(ctx) else {
            return Vec::new();
        };
        // R9157005: a Blade running this text follows, and leads no one as it does.
        if facts.forced && ctx.self_.as_ref().is_some_and(|me| is_card(&me.def_id, BLADE)) {
            return Vec::new();
        }
        let target = match hero_seat_of(&facts.target_id) {
            Some(seat) if seat == ctx.controller => ForcedTarget::Spec {
                spec: TargetSpec::SelfHero,
            },
            Some(_) => ForcedTarget::Spec {
                spec: TargetSpec::EnemyHero,
            },
            None => ForcedTarget::Instance {
                instance_id: facts.target_id,
            },
        };
        vec![forced_attacks(ForcedAttacksArgs {
            attackers: ForcedAttackerFilter {
                side: Some(ForcedSide::SelfSide),
                def_id: Some(BLADE.to_string()),
                others: Some(true),
                ..ForcedAttackerFilter::default()
            },
            target,
        })]
    })
}

fn ishtar(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            (0..param_or(&*ctx, "blades", BLADES))
                .map(|_| summon(json_as(json!({ "defId": BLADE, "radiant": radiant }))))
                .collect()
        })),
        after_attack: Some(blades_follow()),
        after_attack_even_if_gone: true,
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: ishtar(false),
        radiant: ishtar(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::catalog::is_card;
    use jackioh_engine::effects::fuse_cards;

    use super::{BLADE, ID};
    use crate::testing::*;

    const WALL: &str = "stand-in (1) 0/30";
    const WALL_HEALTH: i32 = 30;

    fn blades(s: &Scenario) -> Vec<CardInstance> {
        units_on_field_of(s.state(), P1)
            .into_iter()
            .filter(|unit| unit.def_id == BLADE)
            .cloned()
            .collect()
    }

    fn played(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER] },
            "p2": { "hand": [FILLER], "field": [WALL] },
        }));
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    #[test]
    fn its_cry_summons_four_living_blades() {
        let s = played(false);
        let blades = nonempty(blades(&s), "a Living Blade");
        assert_eq!(blades.len() as i32, super::BLADES);
        assert!(blades.iter().all(|blade| !blade.radiant));
    }

    #[test]
    fn radiant_its_cry_summons_four_radiant_living_blades() {
        let s = played(true);
        let blades = nonempty(blades(&s), "a Living Blade");
        assert_eq!(blades.len() as i32, super::BLADES);
        assert!(blades.iter().all(|blade| blade.radiant));
    }

    fn follow(radiant: bool) {
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "field": [{ "def": ID, "radiant": radiant }, BLADE, BLADE] },
            "p2": { "hand": [FILLER], "field": [WALL] },
        }));
        let wall = s.unit_at(P2, 1);
        let ishtar = s.unit_at(P1, 1);
        assert!(has_keyword(&s.stats(&ishtar).keywords, KeywordKind::Ranged));
        s.attack(&ishtar, &wall);
        let ishtar_attack = if radiant { 8 } else { 4 };
        s.expect_stats(&wall, json!({ "health": WALL_HEALTH - ishtar_attack - 2 }));
        let attacks =
            collect_events!(s.events(), GameEvent::AttackDeclared { attacker_id, .. } => attacker_id.clone());
        assert_eq!(attacks.len(), 3, "{attacks:?}");
    }

    #[test]
    fn r5865705_its_blades_attack_its_target_after_it() {
        follow(false);
    }

    #[test]
    fn r5865705_radiant_its_blades_attack_its_target_after_it() {
        follow(true);
    }

    #[test]
    fn r5865705_its_blades_follow_it_at_the_hero() {
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "field": [ID, BLADE] },
            "p2": { "hand": [FILLER] },
        }));
        let ishtar = s.unit_at(P1, 1);
        s.attack(&ishtar, "hero");
        s.expect_health(P2, HERO_HEALTH - 4 - 1);
    }

    #[test]
    fn r5865705_the_run_stops_once_the_target_has_left() {
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "field": [ID, BLADE, BLADE] },
            "p2": { "hand": [FILLER], "field": ["stand-in (1) 0/5"] },
        }));
        let target = s.unit_at(P2, 1);
        let ishtar = s.unit_at(P1, 1);
        s.attack(&ishtar, &target);
        s.expect_in_zone(&target, "graveyard");
        let attacks =
            collect_events!(s.events(), GameEvent::AttackDeclared { attacker_id, .. } => attacker_id.clone());
        assert_eq!(
            attacks.len(),
            2,
            "one Blade finishes it, the other stays: {attacks:?}"
        );
    }

    #[test]
    fn r5865907_destroyed_as_it_attacks_its_attack_is_called_off_and_no_blade_follows() {
        // Ranged, it takes no strike back, so only a reveal kills it in its attack: IA #68 Short Circuit.
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "field": [ID, BLADE, BLADE] },
            "p2": { "hand": [FILLER], "field": [WALL], "backrow": [{ "def": "infiniteassault-068", "faceUp": false }] },
        }));
        let wall = s.unit_at(P2, 1);
        let ishtar = s.unit_at(P1, 1);
        s.attack(&ishtar, &wall);
        s.expect_in_zone(&ishtar, "graveyard");
        s.expect_stats(&wall, json!({ "health": WALL_HEALTH }));
        let attacks =
            collect_events!(s.events(), GameEvent::AttackDeclared { attacker_id, .. } => attacker_id.clone());
        assert_eq!(attacks, vec![ishtar.id.clone()], "no Blade follows a called-off attack");
    }

    #[test]
    fn r64_a_blade_with_no_open_unit_zone_takes_the_backrow() {
        let filler_unit = "stand-in (1) 1/1";
        let mut s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "field": [filler_unit, filler_unit, filler_unit] },
            "p2": { "hand": [FILLER] },
        }));
        s.play(ID, json!({ "zone": 4 }));
        let in_units =
            s.state().players[P1].units.iter().flatten().flatten().filter(|card| card.def_id == BLADE).count() as i32;
        let in_backrow =
            s.state().players[P1].backrow.iter().flatten().filter(|card| card.def_id == BLADE).count() as i32;
        assert_eq!(in_units, 1, "one open unit zone");
        assert_eq!(in_backrow, super::BLADES - 1, "the rest stand in the backrow");
    }

    /// Fuzz seed 17915: a Living Blade Ishtar is fused into is still one (R9157000). It leads the others and
    /// follows neither itself nor one like it.
    #[test]
    fn r9157005_a_blade_running_her_text_leads_the_others_once() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [FILLER], "field": [BLADE, BLADE, BLADE] },
                "p2": { "hand": [FILLER], "field": [WALL] },
            }));
            let field: Vec<CardInstance> = blades(&s);
            for blade in &field[..2] {
                let fused = fuse_cards(json_as(json!({
                    "instanceIds": [blade.id],
                    "defIds": [ID],
                    "radiantIngredients": radiant,
                    "targetInstanceId": blade.id,
                })));
                crate::run_as(&mut s, fused, P1);
                assert!(is_card(&s.card(&blade.id).def_id, BLADE), "still a Living Blade");
            }
            let wall = s.unit_at(P2, 1);
            s.attack(&field[0], &wall);
            let attacks = collect_events!(s.events(), GameEvent::AttackDeclared { attacker_id, .. } => attacker_id.clone());
            let each: Vec<String> = field.iter().map(|blade| blade.id.clone()).collect();
            assert_eq!(attacks, each, "radiant {radiant}: each attacks once");
        }
    }
}
