//! SPEC §8.16 VG #20 Book of Eulogies (R5865100, R5865601).
//! The aura is §10.4 layer 5 over its controller's Units (R12), the declared `attack`, read on every read.
//! "Whenever one attacks" is an `attackDeclared` trigger on any attack of a Unit its controller controls,
//! declared or forced (R5865601), each attack of a Windfury Unit counted, healing their hero the declared
//! `heal` (§6.3).

use jackioh_engine::effects::heal;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-020";

fn aura() -> AuraHook {
    aura_hook(|a| {
        let controller = a.self_.controller;
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| unit.controller == controller),
            mod_: StatMod {
                attack: Some(param(&a, "attack")),
                ..StatMod::default()
            },
        }]
    })
}

/// R5865601: one of its controller's Units attacks.
fn ally_attacks(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::AttackDeclared { attacker_id, .. } = event else {
        return false;
    };
    find_instance(ctx.state, attacker_id).is_some_and(|attacker| attacker.controller == ctx.controller)
}

pub fn script() -> CardScripts {
    let base = Script {
        aura: Some(aura()),
        triggers: vec![
            TriggerDef::new("book-of-eulogies", &[GameEventType::AttackDeclared], |ctx, _event| {
                vec![heal(json_as(
                    json!({ "target": { "of": "selfHero" }, "amount": param(&*ctx, "heal") }),
                ))]
            })
            .with_when(ally_attacks),
        ],
        ..Script::default()
    };
    // The same script: the Radiant face's +2 and 6 are its declared `attack` and `heal`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const WALL: &str = "stand-in (0) 0/30";
    const BODY: &str = "stand-in (0) 2/2 Rush";
    const START: i32 = 20;

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true, "lane": 1 }],
                "field": [{ "def": BODY, "lane": 1 }, { "def": BODY, "lane": 2 }],
                "hand": [FILLER],
                "library": filler(4),
                "health": START,
            },
            "p2": {
                "field": [{ "def": BODY, "lane": 1 }, { "def": WALL, "lane": 2 }],
                "hand": [FILLER],
                "library": filler(4),
                "health": START,
            },
        }))
    }

    fn check(radiant: bool, attack: i32, heal: i32) {
        let mut s = board(radiant);
        let mine = s.unit_at(P1, 1).id;
        let theirs = s.unit_at(P2, 1).id;
        assert_eq!(s.stats(&mine).attack, 2 + attack, "its controller's Units");
        assert_eq!(s.stats(&theirs).attack, 2, "not the enemy's");
        let wall = s.unit_at(P2, 2).id;
        s.attack(&mine, &wall);
        s.expect_health(P1, START + heal);
        let other = s.unit_at(P1, 2).id;
        s.attack(&other, "hero");
        s.expect_health(P1, START + 2 * heal);
        s.expect_health(P2, START - (2 + attack));
    }

    #[test]
    fn r5865601_base_units_have_1_attack_and_each_attack_heals_your_hero_2() {
        check(false, 1, 2);
    }

    #[test]
    fn r5865601_radiant_units_have_2_attack_and_each_attack_heals_your_hero_6() {
        check(true, 2, 6);
    }

    /// VG #25 Tornado Trigger: its Activate makes a Unit of yours attack 3 times (forced, R53).
    const TORNADO: &str = "vainglorious-025";
    const WINDFURY: &str = "stand-in (0) 1/30 Windfury";

    fn heals_per_attack(s: &Scenario) -> usize {
        s.events_of(GameEventType::AttackDeclared).len()
    }

    #[test]
    fn r5865601_each_windfury_attack_and_each_forced_attack_heals() {
        let mut s = scenario(json!({
            "seed": "book-windfury-forced",
            "p1": {
                "backrow": [
                    { "def": ID, "faceUp": true, "lane": 1 },
                    { "def": TORNADO, "faceUp": true, "lane": 2 },
                ],
                "field": [{ "def": WINDFURY, "lane": 1 }],
                "hand": [FILLER],
                "library": filler(4),
                "health": START,
            },
            "p2": { "field": [{ "def": WALL, "lane": 1 }], "hand": [FILLER], "library": filler(4) },
        }));
        let mine = s.unit_at(P1, 1).id;
        let wall = s.unit_at(P2, 1).id;
        s.attack(&mine, &wall);
        s.attack(&mine, &wall);
        assert_eq!(heals_per_attack(&s), 2, "Windfury's two attacks");
        s.expect_health(P1, START + 2 * 2);
        s.activate(TORNADO, json!({ "targets": [{ "pick": "instance", "instanceId": mine }] }));
        assert_eq!(heals_per_attack(&s), 2 + 3, "and Tornado Trigger's three forced attacks");
        s.expect_health(P1, START + 5 * 2);
    }

    #[test]
    fn r5865601_an_enemy_attack_heals_no_one() {
        let mut s = board(false);
        s.end_turn();
        let theirs = s.unit_at(P2, 1).id;
        s.attack(&theirs, "hero");
        s.expect_health(P1, START - 2);
        s.expect_health(P2, START);
    }
}
