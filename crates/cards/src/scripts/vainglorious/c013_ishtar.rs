//! SPEC §8.16 VG #13 Ishtar (R5865705, R53, R2396000, R64).
//! Cry: `BLADES` summons of VG #13.1 (Radiant on the Radiant face) into R64's zones, a Flexible Blade
//! taking the backrow when the unit row is full. "Whenever this attacks" is `after_attack`, run even for
//! an Ishtar gone in that combat (R2396000): each friendly Living Blade then attacks its target, lane
//! order, as a forced attack (R53); the run stops once the target has left (R5865705).

use jackioh_engine::combat::{after_attack_of, hero_seat_of};
use jackioh_engine::effects::{
    ForcedAttackerFilter, ForcedAttacksArgs, ForcedSide, ForcedTarget, forced_attacks, summon,
};
use jackioh_engine::prelude::*;

use super::c013_1_living_blade::ID as BLADE;

pub const ID: &str = "vainglorious-013";

/// "Summon 4 Living Blades".
pub const BLADES: i32 = 4;

fn blades_follow() -> Hook {
    hook(|ctx| {
        let Some(facts) = after_attack_of(ctx) else {
            return Vec::new();
        };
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
                ..ForcedAttackerFilter::default()
            },
            target,
        })]
    })
}

fn ishtar(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            (0..BLADES)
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
}
