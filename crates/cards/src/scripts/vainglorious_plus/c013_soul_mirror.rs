//! SPEC §8.19 VG+ #13 Soul Mirror (R9663142, R57, R64, R53, R174).
//! Each Unit the opponent controls, in R68's order, is copied (R57) into its caster's leftmost open zone (R64),
//! Radiant from the Radiant face (`summon_mirror`), until no zone is open. With every copy landed, each in turn
//! makes a forced attack (R53) on the Unit it copies; one whose original is gone attacks nothing (R174).

use jackioh_engine::prelude::*;

pub const ID: &str = "vaingloriousplus-013";

/// Between a copy's id and its original's, in the attack step's keys.
const AT: &str = ">";

/// The copies this list summoned, each with the Unit it copies.
fn pairs(ctx: &mut EffectContext<'_>) -> Vec<String> {
    summoned_so_far(ctx)
        .into_iter()
        .filter_map(|copy| {
            let original = find_instance(ctx.state, &copy)?.memory.get(MIRROR_OF_KEY)?.as_str()?.to_string();
            Some(format!("{copy}{AT}{original}"))
        })
        .collect()
}

fn attack_its_original(pair: &str) -> Effect {
    let (copy, original) = pair.split_once(AT).unwrap_or((pair, pair));
    forced_attack(json_as(json!({
        "attacker": { "of": "instance", "instanceId": copy },
        "target": { "of": "instance", "instanceId": original },
    })))
}

fn soul_mirror(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let enemies = BoardScope {
                side: Some(ScopeSide::Enemy),
                ..BoardScope::default()
            };
            let mut effects: Vec<Effect> = cards_in_scope(&*ctx, &enemies)
                .into_iter()
                .map(|unit| {
                    summon_mirror(SummonMirrorArgs {
                        of: TargetSpec::Instance { instance_id: unit.id },
                        radiant: radiant.then_some(true),
                    })
                })
                .collect();
            effects.push(for_each_card(ForEachCardArgs {
                cards: Arc::new(pairs),
                each: Arc::new(attack_its_original),
            }));
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: soul_mirror(false),
        radiant: soul_mirror(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::effects::buff;

    const WALL: &str = "stand-in (1) 2/20 R4/40";

    fn board(radiant: bool, own: Value, enemy: Value) -> Scenario {
        weapon_board(
            "vgp-013",
            json!({ "hand": [card_spec(ID, radiant), FILLER], "mana": 10, "field": own }),
            json!({ "field": enemy, "hand": [FILLER] }),
        )
    }

    fn walls() -> Value {
        json!([{ "def": WALL, "lane": 2 }, { "def": WALL, "lane": 4 }])
    }

    fn declared(s: &Scenario) -> Vec<(String, String)> {
        collect_events!(s.last_events(), GameEvent::AttackDeclared { attacker_id, target_id, .. } => (attacker_id.clone(), target_id.clone()))
    }

    #[test]
    fn r9663142_each_copy_attacks_its_original() {
        let mut s = board(false, json!([]), walls());
        let originals = [s.unit_at(P2, 2).id, s.unit_at(P2, 4).id];
        s.play(ID, json!({}));
        let copies = [s.unit_at(P1, 1), s.unit_at(P1, 2)];
        assert!(copies.iter().all(|copy| copy.def_id == s.card(originals[0].as_str()).def_id && !copy.radiant));
        let expected: Vec<(String, String)> = copies
            .iter()
            .zip(&originals)
            .map(|(copy, original)| (copy.id.clone(), original.clone()))
            .collect();
        assert_eq!(declared(&s), expected);
        for original in &originals {
            s.expect_stats(original.as_str(), json!({ "health": 18 }));
        }
        for copy in &copies {
            s.expect_stats(copy, json!({ "health": 18 }));
        }
    }

    #[test]
    fn r9663142_radiant_summons_radiant_copies() {
        let mut s = board(true, json!([]), walls());
        let original = s.unit_at(P2, 2).id;
        s.play(ID, json!({}));
        assert!(s.unit_at(P1, 1).radiant && s.unit_at(P1, 2).radiant);
        s.expect_stats(original.as_str(), json!({ "health": 16 }));
        assert!(!s.card(original.as_str()).radiant);
    }

    #[test]
    fn r9663142_the_copies_past_the_open_zones_are_not_summoned() {
        let own: Vec<Value> = [1, 2, 3, 5].iter().map(|lane| json!({ "def": VANILLA, "lane": lane })).collect();
        let mut s = board(false, json!(own), walls());
        let (first, second) = (s.unit_at(P2, 2).id, s.unit_at(P2, 4).id);
        s.play(ID, json!({}));
        assert_eq!(s.unit_at(P1, 4).def_id, s.card(first.as_str()).def_id);
        assert_eq!(declared(&s).len(), 1);
        s.expect_stats(second.as_str(), json!({ "health": 20 }));
    }

    #[test]
    fn a_copy_keeps_its_originals_buffs() {
        let mut s = board(false, json!([]), json!([{ "def": WALL, "lane": 1 }]));
        let id = s.unit_at(P2, 1).id;
        let grown = json!({ "target": { "of": "instance", "instanceId": id }, "attack": 3, "health": 3 });
        run_as(&mut s, buff(json_as(grown)), P2);
        s.play(ID, json!({}));
        let copy = s.unit_at(P1, 1);
        s.expect_stats(&copy, json!({ "attack": 5, "maxHealth": 23 }));
    }

    #[test]
    fn with_no_enemy_unit_it_does_nothing() {
        let mut s = board(false, json!([{ "def": VANILLA, "lane": 1 }]), json!([]));
        s.play(ID, json!({}));
        assert!(declared(&s).is_empty());
        assert!(s.unit(P1, 2).is_none());
    }
}
