//! SPEC §8.16 VG #192.1 Vain Golem (R89, R7776000, R7784000, R7784001, R2476000, R8686001).
//! After each attack it counts the attack in memory and is given Lucky +1 (`grant_keyword`). Its Death, read
//! off the Golem as it died (R89), rolls 3 Minions plus one per counted attack on `MINION_ODDS`, each roll
//! with its Lucky and its controller's luck (R7784000), and summons each (R64), Radiant on the Radiant face.

use jackioh_engine::prelude::*;

use crate::minions::summon_minion;
use crate::query::roll_minion;

pub const ID: &str = "vainglorious-192-1";

const DEATH_MINIONS: i32 = 3;
const LUCKY: i32 = 1;
const ATTACKS: &str = "attacks";

fn golem_attacks(card: Option<&CardInstance>) -> i64 {
    card.and_then(|card| card.memory.get(ATTACKS)).and_then(Value::as_i64).unwrap_or(0)
}

/// R8686001, R2476000: on the field, the Minions its Death summons now, after "Death: Summon {units}": those
/// and one per attack counted (R78 forgets them off the field). Each attack was public.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let units = param_or(&ctx, "units", DEATH_MINIONS);
        let count = units + golem_attacks(Some(ctx.self_)) as i32;
        vec![count_preview(&format!("Death: Summon {units}"), count)]
    })
}

fn golem(radiant: bool) -> Script {
    Script {
        after_attack: Some(hook(|ctx| {
            let attacks = golem_attacks(ctx.live_self()) + 1;
            let lucky = param_or(&*ctx, "lucky", LUCKY);
            vec![
                remember(json_as(json!({ "key": ATTACKS, "value": attacks }))),
                grant_keyword(json_as(
                    json!({ "target": { "of": "self" }, "keyword": { "kind": "Lucky", "n": lucky } }),
                )),
            ]
        })),
        death: Some(hook(move |ctx| {
            let Some(golem) = ctx.self_.clone() else {
                return vec![];
            };
            let count = i64::from(param_or(&*ctx, "units", DEATH_MINIONS)) + golem_attacks(Some(&golem));
            let lucky = lucky_on(&*ctx.state, &golem) + luck_of(&*ctx.state, ctx.controller);
            (0..count)
                .map(|_| roll_minion(&mut *ctx.sink.rng, lucky))
                .filter(|def_id| !def_id.is_empty())
                .map(|def_id| summon_minion(def_id, radiant))
                .collect()
        })),
        preview: Some(preview()),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: golem(false),
        radiant: golem(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const WALL: &str = "stand-in (1) 0/30";
    const SMALL: &str = "stand-in (1) 1/1";
    const KILL: &str = "stand-in (1) 30/30";
    const SURE_LUCK: i32 = 300;

    fn golem(radiant: bool, p2_field: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": "vain-golem",
            "p1": { "field": [{ "def": ID, "radiant": radiant }], "hand": [HIT_JOB], "mana": 9, "library": filler(4) },
            "p2": { "field": p2_field, "library": filler(4) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s
    }

    fn minions_of(s: &Scenario, player: PlayerId) -> Vec<CardInstance> {
        let ids: Vec<&str> = MINION_ODDS.iter().map(|odds| odds.def_id).collect();
        jackioh_engine::zones::active_units_of(s.state(), player)
            .into_iter()
            .filter(|card| ids.contains(&card.def_id.as_str()))
            .cloned()
            .collect()
    }

    fn hit_the_golem(s: &mut Scenario) {
        let id = s.card(ID).id.clone();
        s.play(HIT_JOB, pick::targets(pick::id(&id)));
    }

    #[test]
    fn declares_its_death_minions_and_lucky_at_the_printed_values() {
        let params = crate::card_def(ID).params.clone().unwrap_or_default();
        let printed: Vec<(&str, i32, i32)> =
            params.iter().map(|param| (param.key.as_str(), param.base, param.radiant)).collect();
        assert_eq!(printed, vec![("units", DEATH_MINIONS, DEATH_MINIONS), ("lucky", LUCKY, LUCKY)]);
    }

    #[test]
    fn r7784000_its_death_summons_three_random_minions() {
        let mut s = golem(false, json!([]));
        hit_the_golem(&mut s);
        let minions = minions_of(&s, P1);
        assert_eq!(minions.len(), 3);
        assert!(minions.iter().all(|minion| !minion.radiant), "base Minions");
    }

    #[test]
    fn r7784000_the_radiant_face_summons_radiant_minions() {
        let mut s = golem(true, json!([]));
        hit_the_golem(&mut s);
        let minions = minions_of(&s, P1);
        assert_eq!(minions.len(), 3);
        assert!(minions.iter().all(|minion| minion.radiant), "Radiant Minions");
    }

    #[test]
    fn r7784001_after_each_attack_its_death_summons_a_minion_more_and_it_gains_lucky_1() {
        let mut s = golem(false, json!([SMALL, WALL]));
        let small = s.unit_at(P2, 1);
        let wall = s.unit_at(P2, 2);
        s.attack(ID, &small);
        assert_eq!(s.card(ID).memory.get(ATTACKS), Some(&json!(1)));
        assert_eq!(lucky_on(s.state(), s.card(ID)), 1, "Lucky +1");
        s.attack(ID, &wall);
        assert_eq!(lucky_on(s.state(), s.card(ID)), 2, "the grants add");
        hit_the_golem(&mut s);
        assert_eq!(minions_of(&s, P1).len(), 5, "3, and one per attack");
    }

    #[test]
    fn r7784000_its_luck_keeps_the_better_minion() {
        let mut s = golem(false, json!([]));
        crate::give_lucky(&mut s, ID, SURE_LUCK);
        hit_the_golem(&mut s);
        let minions = minions_of(&s, P1);
        assert_eq!(minions.len(), 3);
        assert!(
            minions.iter().all(|minion| minion.def_id == "vainglorious-180-4"),
            "so much luck keeps the Minion Captain every time"
        );
    }

    #[test]
    fn r7784001_an_attack_it_dies_in_adds_no_minion() {
        let mut s = golem(false, json!([KILL]));
        let killer = s.unit_at(P2, 1);
        s.attack(ID, &killer);
        assert!(jackioh_engine::zones::active_units_of(s.state(), P1).iter().all(|card| card.def_id != ID), "the Golem died");
        assert_eq!(minions_of(&s, P1).len(), 3, "no after-attack once it is gone");
    }

    /// R8686001 (R2476000): what the card remembers, shown in its text.
    mod r8686001_shows_what_it_remembers {
        use super::*;
        fn board(def: Value) -> Scenario {
            scenario(json!({
                "seed": "remembered",
                "p1": { "field": [def], "hand": [FILLER, FILLER], "library": crate::filler(4), "mana": 10 },
                "p2": idle(),
            }))
        }

        #[test]
        fn r8686001_it_shows_the_minions_its_death_summons_now() {
            let mut s = board(json!({ "def": super::super::ID, "lane": 1 }));
            let id = s.card(super::super::ID).id.clone();
            assert_eq!(crate::preview_seen(&s, P1, &id), vec![("Death: Summon 3".to_string(), 3, None)]);
            crate::remembering(&mut s, &id, super::super::ATTACKS, json!(2));
            assert_eq!(crate::preview_seen(&s, P2, &id), vec![("Death: Summon 3".to_string(), 5, None)]);
        }
    }
}
